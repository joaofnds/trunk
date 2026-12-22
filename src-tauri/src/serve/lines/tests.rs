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
