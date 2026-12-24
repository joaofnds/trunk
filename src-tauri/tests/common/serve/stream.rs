use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

/// One direction of an in-memory stream. A write returns once the reader has taken
/// the bytes, so a second write returning says the first was read in full.
pub(crate) fn pipe() -> (PipeWriter, PipeReader) {
    pipe_holding(0)
}

/// One direction of an in-memory stream that takes `writes` writes before a writer
/// has to wait for the reader.
pub(crate) fn pipe_holding(writes: usize) -> (PipeWriter, PipeReader) {
    let (written, reads) = sync_channel(writes);
    (
        PipeWriter(written),
        PipeReader {
            reads,
            unread: Vec::new(),
        },
    )
}

pub(crate) struct PipeWriter(SyncSender<Vec<u8>>);

impl Write for PipeWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .send(bytes.to_vec())
            .map(|()| bytes.len())
            .map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub(crate) struct PipeReader {
    reads: Receiver<Vec<u8>>,
    unread: Vec<u8>,
}

impl Read for PipeReader {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        if self.unread.is_empty() {
            match self.reads.recv() {
                Ok(written) => self.unread = written,
                Err(_) => return Ok(0),
            }
        }

        let taken = into.len().min(self.unread.len());
        into[..taken].copy_from_slice(&self.unread[..taken]);
        self.unread.drain(..taken);
        Ok(taken)
    }
}
