use crate::test_random::SeededRandom;

/// Texts and edits of them, the same ones on every run.
pub(super) struct GeneratedTexts(SeededRandom);

impl GeneratedTexts {
    pub(super) const fn from_seed(seed: u64) -> Self {
        Self(SeededRandom::from_seed(seed))
    }

    fn line(&mut self) -> &'static str {
        [
            "a\n", "b\n", "c\n", "  a\n", "a  \n", "\tb\n", "d\n", "}\n", "\n",
        ][self.0.below(9)]
    }

    pub(super) fn text(&mut self) -> Vec<&'static str> {
        (0..self.0.below(12)).map(|_| self.line()).collect()
    }

    pub(super) fn edited(&mut self, lines: &[&'static str]) -> Vec<&'static str> {
        let mut edited = lines.to_vec();
        for _ in 0..=self.0.below(3) {
            let at = self.0.below(edited.len() + 1);
            match self.0.below(3) {
                0 => edited.insert(at, self.line()),
                1 if at < edited.len() => {
                    edited.remove(at);
                }
                _ if at < edited.len() => edited[at] = self.line(),
                _ => edited.push(self.line()),
            }
        }
        edited
    }
}
