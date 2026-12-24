//! The viewer's lines, read without ever holding more than one request's worth.

use std::io::{ErrorKind, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const CHUNK: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// A line no longer than the limit, without its newline.
    Whole(Vec<u8>),
    /// A line longer than the limit, discarded up to its newline.
    Oversized,
}

pub(super) struct Lines<R> {
    input: R,
    limit: usize,
    heard: Arc<AtomicBool>,
    unread: Vec<u8>,
    chunk: Vec<u8>,
}

impl<R: Read> Lines<R> {
    /// `heard` is set whenever a byte arrives, whether or not it ends a line.
    pub(super) fn new(input: R, limit: usize, heard: Arc<AtomicBool>) -> Self {
        Self {
            input,
            limit,
            heard,
            unread: Vec::new(),
            chunk: vec![0; CHUNK],
        }
    }

    /// The next line, or `None` once the input has ended.
    pub(super) fn next(&mut self) -> Option<Line> {
        let mut discarding = false;
        let mut searched = 0;

        loop {
            if let Some(newline) = self.unread[searched..]
                .iter()
                .position(|byte| *byte == b'\n')
            {
                let mut line: Vec<u8> = self.unread.drain(..=searched + newline).collect();
                line.pop();
                let oversized = discarding || line.len() > self.limit;
                return Some(if oversized {
                    Line::Oversized
                } else {
                    Line::Whole(line)
                });
            }

            if self.unread.len() > self.limit {
                discarding = true;
                self.unread.clear();
            }
            searched = self.unread.len();
            if !self.read_more() {
                return None;
            }
        }
    }

    /// Whether the input gave more bytes. It gives none once it has ended or failed.
    fn read_more(&mut self) -> bool {
        loop {
            match self.input.read(&mut self.chunk) {
                Ok(0) => return false,
                Ok(read) => {
                    self.heard.store(true, Ordering::Relaxed);
                    self.unread.extend_from_slice(&self.chunk[..read]);
                    return true;
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => {
                    eprintln!("trunk serve: the input could not be read: {error}");
                    return false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
