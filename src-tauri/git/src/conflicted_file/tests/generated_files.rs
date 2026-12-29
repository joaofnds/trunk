use crate::test_random::SeededRandom;

pub(in crate::conflicted_file) struct GeneratedFiles(SeededRandom);

impl GeneratedFiles {
    pub(in crate::conflicted_file) const fn from_seed(seed: u64) -> Self {
        Self(SeededRandom::from_seed(seed))
    }

    pub(in crate::conflicted_file) fn file(&mut self) -> Vec<String> {
        let len = 4 + self.0.below(24);
        (0..len).map(|_| self.line()).collect()
    }

    fn line(&mut self) -> String {
        ["a", "b", "c", "}", "", "d"][self.0.below(6)].to_owned()
    }

    pub(in crate::conflicted_file) fn edited(&mut self, base: &[String]) -> String {
        let lines = self.edit(base);
        self.text(&lines)
    }

    fn edit(&mut self, base: &[String]) -> Vec<String> {
        let mut lines = base.to_vec();
        for _ in 0..=self.0.below(4) {
            let at = self.0.below(lines.len() + 1);
            match self.0.below(3) {
                0 if at < lines.len() => drop(lines.remove(at)),
                1 if at < lines.len() => lines[at] = format!("{}y", self.line()),
                _ => lines.insert(at, format!("{}x", self.line())),
            }
        }

        lines
    }

    pub(in crate::conflicted_file) fn text(&mut self, lines: &[String]) -> String {
        let text = lines.join("\n");
        let ends_in_newline = self.0.below(4) != 0;

        if ends_in_newline && !text.is_empty() {
            text + "\n"
        } else {
            text
        }
    }
}
