//! The viewer's lines, read without ever holding more than one request's worth.

use std::io::{ErrorKind, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const CHUNK: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// A line no longer than the limit, without its newline.
    Whole(Vec<u8>),
    /// A line longer than the limit, discarded up to its newline.
    Oversized,
}

pub struct Lines<R> {
    input: R,
    limit: usize,
    heard: Arc<AtomicBool>,
    unread: Vec<u8>,
    chunk: Vec<u8>,
}

impl<R: Read> Lines<R> {
    /// `heard` is set whenever a byte arrives, whether or not it ends a line.
    pub fn new(input: R, limit: usize, heard: Arc<AtomicBool>) -> Self {
        Self {
            input,
            limit,
            heard,
            unread: Vec::new(),
            chunk: vec![0; CHUNK],
        }
    }

    /// The next line, or `None` once the input has ended.
    pub fn next(&mut self) -> Option<Line> {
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
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Hands out its chunks one read at a time, as a stream would.
    struct Chunks(VecDeque<&'static [u8]>);

    impl Read for Chunks {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            let Some(chunk) = self.0.pop_front() else {
                return Ok(0);
            };
            into[..chunk.len()].copy_from_slice(chunk);
            Ok(chunk.len())
        }
    }

    fn lines(limit: usize, chunks: &[&'static [u8]]) -> (Lines<Chunks>, Arc<AtomicBool>) {
        let heard = Arc::new(AtomicBool::new(false));
        let input = Chunks(chunks.iter().copied().collect());
        (Lines::new(input, limit, Arc::clone(&heard)), heard)
    }

    fn whole(line: &[u8]) -> Line {
        Line::Whole(line.to_vec())
    }

    #[test]
    fn reads_each_line_without_its_newline() {
        let (mut lines, _) = lines(16, &[b"one\ntwo\n"]);

        assert_eq!(lines.next(), Some(whole(b"one")));
        assert_eq!(lines.next(), Some(whole(b"two")));
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn joins_a_line_that_arrives_in_pieces() {
        let (mut lines, _) = lines(16, &[b"on", b"e\ntw", b"o\n"]);

        assert_eq!(lines.next(), Some(whole(b"one")));
        assert_eq!(lines.next(), Some(whole(b"two")));
    }

    #[test]
    fn a_line_as_long_as_the_limit_is_whole() {
        let (mut lines, _) = lines(4, &[b"four\n"]);

        assert_eq!(lines.next(), Some(whole(b"four")));
    }

    #[test]
    fn a_line_over_the_limit_is_oversized_and_the_next_is_read() {
        let (mut lines, _) = lines(4, &[b"fiver\nnext\n"]);

        assert_eq!(lines.next(), Some(Line::Oversized));
        assert_eq!(lines.next(), Some(whole(b"next")));
    }

    #[test]
    fn a_line_that_passes_the_limit_across_reads_is_oversized() {
        let (mut lines, _) = lines(4, &[b"12345", b"67890", b"12345", b"\nnext\n"]);

        assert_eq!(lines.next(), Some(Line::Oversized));
        assert_eq!(lines.next(), Some(whole(b"next")));
    }

    #[test]
    fn a_line_over_the_limit_is_not_held_past_one_read() {
        let (mut lines, _) = lines(4, &[b"12345", b"67890", b"12345"]);

        assert_eq!(lines.next(), None);
        assert!(
            lines.unread.len() <= 4 + 5,
            "held {} bytes of a line already over the limit",
            lines.unread.len()
        );
    }

    #[test]
    fn an_unfinished_line_at_the_end_of_input_is_dropped() {
        let (mut lines, _) = lines(16, &[b"one\nunfin"]);

        assert_eq!(lines.next(), Some(whole(b"one")));
        assert_eq!(lines.next(), None);
    }

    #[test]
    fn nothing_is_heard_before_a_byte_is_read() {
        let (mut lines, heard) = lines(16, &[]);

        let end = lines.next();

        assert_eq!(end, None);
        assert!(!heard.load(Ordering::Relaxed));
    }

    #[test]
    fn the_bytes_of_an_unfinished_line_are_heard() {
        let (mut lines, heard) = lines(16, &[b"unfin"]);

        let end = lines.next();

        assert_eq!(end, None);
        assert!(heard.load(Ordering::Relaxed));
    }
}
