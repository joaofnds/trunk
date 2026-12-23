/// Git's conflict markers at one size: a run of exactly that many marker characters,
/// then the end of the line, or a space and a label where git writes one.
pub(super) struct Markers {
    size: usize,
}

impl Markers {
    pub(super) const fn new(size: usize) -> Self {
        Self { size }
    }

    pub(super) fn opens(&self, line: &str) -> bool {
        self.is_marker(line, '<', true)
    }

    pub(super) fn starts_base(&self, line: &str) -> bool {
        self.is_marker(line, '|', true)
    }

    pub(super) fn separates(&self, line: &str) -> bool {
        self.is_marker(line, '=', false)
    }

    pub(super) fn closes(&self, line: &str) -> bool {
        self.is_marker(line, '>', true)
    }

    fn is_marker(&self, line: &str, marker: char, labelled: bool) -> bool {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let run = line.chars().take_while(|&c| c == marker).count();
        let rest = &line[run..];

        run == self.size && (rest.is_empty() || (labelled && rest.starts_with(' ')))
    }
}
