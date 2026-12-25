use std::io::{BufRead, Read};

use crate::machines::Heard;

/// A server's output whose link is heard whenever bytes of it arrive, whether or not
/// they end a message. No beat can arrive in the middle of a large reply, so its
/// bytes are what says the link still carries something.
pub(super) struct ListenedOutput<'link, Output> {
    pub(super) output: Output,
    pub(super) heard: &'link Heard,
}

impl<Output: Read> Read for ListenedOutput<'_, Output> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let read = self.output.read(into)?;
        if read > 0 {
            self.heard.something();
        }

        Ok(read)
    }
}

impl<Output: BufRead> BufRead for ListenedOutput<'_, Output> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        let arrived = self.output.fill_buf()?;
        if !arrived.is_empty() {
            self.heard.something();
        }

        Ok(arrived)
    }

    fn consume(&mut self, read: usize) {
        self.output.consume(read);
    }
}
