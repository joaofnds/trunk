//! The one writer of the server's output.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::gate::{Gate, Place};

/// Every message goes through here, so two threads never interleave their bytes.
pub struct Output {
    sink: Mutex<Box<dyn Write + Send>>,
    open: AtomicBool,
    gate: Arc<Gate>,
}

impl Output {
    pub fn new(sink: impl Write + Send + 'static, gate: Arc<Gate>) -> Self {
        Self {
            sink: Mutex::new(Box::new(sink)),
            open: AtomicBool::new(true),
            gate,
        }
    }

    pub fn message(&self, line: &str) {
        self.write(line, &[], ());
    }

    /// Write the reply to the request that holds `place`: `line`, then the raw bytes
    /// it names. The place is given up when the reply's turn to be written comes, so
    /// a viewer that has read a reply can send its next request at once.
    pub fn reply(&self, place: Place, line: &str, bytes: &[u8]) {
        self.write(line, bytes, place);
    }

    /// A write that fails closes the output.
    fn write<T>(&self, line: &str, bytes: &[u8], given_up_at_its_turn: T) {
        if !self.is_open() {
            return;
        }

        let mut sink = self.sink.lock().expect("no thread panics while it writes");
        drop(given_up_at_its_turn);
        let written = if self.is_open() {
            sink.write_all(line.as_bytes())
                .and_then(|()| sink.write_all(b"\n"))
                .and_then(|()| sink.write_all(bytes))
                .and_then(|()| sink.flush())
        } else {
            Ok(())
        };
        drop(sink);

        if written.is_err() || !self.is_open() {
            self.close();
        }
    }

    /// Drop every later message, end the server once no command is running, and let
    /// go of the sink so that whoever reads it sees the end. It waits for no lock, so
    /// it returns while another thread is stuck in a write, and that thread lets go
    /// of the sink when its write returns.
    pub fn close(&self) {
        if self.open.swap(false, Ordering::SeqCst) {
            self.gate.abandon_replies();
            self.gate.close();
        }

        if let Ok(mut sink) = self.sink.try_lock() {
            *sink = Box::new(std::io::sink());
        }
    }

    fn is_open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }
}
