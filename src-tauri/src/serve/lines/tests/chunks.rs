use std::collections::VecDeque;
use std::io::Read;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use crate::serve::lines::{Line, Lines};

pub(super) struct Chunks(pub(super) VecDeque<&'static [u8]>);

impl Read for Chunks {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let Some(chunk) = self.0.pop_front() else {
            return Ok(0);
        };

        into[..chunk.len()].copy_from_slice(chunk);

        Ok(chunk.len())
    }
}

pub(super) fn lines(limit: usize, chunks: &[&'static [u8]]) -> (Lines<Chunks>, Arc<AtomicBool>) {
    let heard = Arc::new(AtomicBool::new(false));
    let input = Chunks(chunks.iter().copied().collect());

    (Lines::new(input, limit, Arc::clone(&heard)), heard)
}

pub(super) fn whole(line: &[u8]) -> Line {
    Line::Whole(line.to_vec())
}
