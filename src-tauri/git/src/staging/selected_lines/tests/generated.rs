//! Small texts and edits of them, the same ones on every run.

const LINES: [&[u8]; 8] = [
    b"a\n",
    b"b\n",
    b"\n",
    b"}\n",
    b"  a\n",
    b"a \r\n",
    b"-- a\n",
    b"\\ No newline\n",
];

pub(super) struct Generated {
    state: u64,
}

impl Generated {
    pub(super) const fn from_seed(seed: u64) -> Self {
        Self {
            state: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
        }
    }

    pub(super) fn change(&mut self) -> (Vec<u8>, Vec<u8>) {
        let old: Vec<_> = (0..self.below(16)).map(|_| self.line()).collect();
        let mut new = old.clone();
        for _ in 0..=self.below(5) {
            self.edit(&mut new);
        }

        (self.joined(&old), self.joined(&new))
    }

    pub(super) fn split(&mut self, lines: &[u32]) -> (Vec<u32>, Vec<u32>) {
        lines.iter().partition(|_| self.below(2) == 0)
    }

    fn edit(&mut self, text: &mut Vec<&[u8]>) {
        let at = self.below(text.len() + 1);
        let line = self.line();
        if at == text.len() || self.below(3) == 0 {
            text.insert(at, line);
        } else if self.below(2) == 0 {
            text.remove(at);
        } else {
            text[at] = line;
        }
    }

    /// The lines as one text, the last one sometimes without its newline.
    fn joined(&mut self, lines: &[&[u8]]) -> Vec<u8> {
        let mut text = lines.concat();
        let ends_in_words = lines.last().is_some_and(|line| line.len() > 1);
        if ends_in_words && self.below(3) == 0 {
            text.truncate(text.trim_ascii_end().len());
        }

        text
    }

    fn line(&mut self) -> &'static [u8] {
        LINES[self.below(LINES.len())]
    }

    fn below(&mut self, limit: usize) -> usize {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        let bits = u32::try_from(self.state >> 32).expect("half of the bits are left");

        bits as usize % limit
    }
}
