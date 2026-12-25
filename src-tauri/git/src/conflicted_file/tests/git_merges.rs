/// A fixed-seed generator, so a failure names an input that reproduces.
pub(super) struct Lcg(pub(super) u64);

impl Lcg {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }

    /// Lines drawn from a few that repeat, as braces and blank lines repeat in code.
    pub(super) fn file(&mut self) -> Vec<String> {
        let len = 4 + self.below(24);
        (0..len).map(|_| self.line()).collect()
    }

    fn line(&mut self) -> String {
        ["a", "b", "c", "}", "", "d"][self.below(6)].to_owned()
    }

    fn edit(&mut self, base: &[String]) -> Vec<String> {
        let mut lines = base.to_vec();
        for _ in 0..=self.below(4) {
            let at = self.below(lines.len() + 1);
            match self.below(3) {
                0 if at < lines.len() => drop(lines.remove(at)),
                1 if at < lines.len() => lines[at] = format!("{}y", self.line()),
                _ => lines.insert(at, format!("{}x", self.line())),
            }
        }
        lines
    }

    pub(super) fn edited(&mut self, base: &[String]) -> String {
        let lines = self.edit(base);
        self.text(&lines)
    }

    /// Most files end in a newline, and a few do not.
    pub(super) fn text(&mut self, lines: &[String]) -> String {
        let text = lines.join("\n");
        let ends_in_newline = self.below(4) != 0;
        if ends_in_newline && !text.is_empty() {
            text + "\n"
        } else {
            text
        }
    }
}

pub(super) fn merge(
    base: &str,
    ours: &str,
    theirs: &str,
    configure: impl Fn(&mut git2::MergeFileOptions),
) -> String {
    fn input(content: &str) -> git2::MergeFileInput<'_> {
        let mut input = git2::MergeFileInput::new();
        input.content(content.as_bytes()).path("file");

        input
    }

    // git2 0.21's `merge_file` never initialises libgit2, which then fails with "no
    // error", and opening a config is one call that does.
    drop(git2::Config::new());
    let mut options = git2::MergeFileOptions::new();
    configure(&mut options);
    let result = git2::merge_file(
        &input(base),
        &input(ours),
        &input(theirs),
        Some(&mut options),
    )
    .unwrap();

    String::from_utf8(result.content().to_vec()).unwrap()
}
