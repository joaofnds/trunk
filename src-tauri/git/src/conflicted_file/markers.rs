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
        self.after_marker(line, '<').is_some_and(ends_or_labels)
    }

    pub(super) fn starts_base(&self, line: &str) -> bool {
        self.after_marker(line, '|').is_some_and(ends_or_labels)
    }

    pub(super) fn separates(&self, line: &str) -> bool {
        self.after_marker(line, '=').is_some_and(str::is_empty)
    }

    pub(super) fn closes(&self, line: &str) -> bool {
        self.after_marker(line, '>').is_some_and(ends_or_labels)
    }

    fn after_marker<'line>(&self, line: &'line str, marker: char) -> Option<&'line str> {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let run = line.chars().take_while(|&c| c == marker).count();

        (run == self.size).then(|| &line[run..])
    }
}

fn ends_or_labels(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with(' ')
}
