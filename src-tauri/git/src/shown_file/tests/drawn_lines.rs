use crate::diff::{DiffRequestOptions, staged_diff, unstaged_view_diff};
use crate::line_origin::{LineOrigin, LineOrigins, OriginOptions, UncommittedChange, line_origins};
use crate::shown_file::test_sides::write;
use crate::shown_file::{ShownFile, version_of};
use crate::test_repo::{commit_files, fixture, stage};
use std::path::Path;

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % bound
    }

    fn line(&mut self) -> &'static str {
        [
            "a\n", "b\n", "c\n", "  a\n", "a  \n", "\tb\n", "d\n", "}\n", "\n",
        ][self.below(9)]
    }

    fn text(&mut self) -> Vec<&'static str> {
        (0..self.below(12)).map(|_| self.line()).collect()
    }

    fn edit(&mut self, lines: &[&'static str]) -> Vec<&'static str> {
        let mut edited = lines.to_vec();
        for _ in 0..=self.below(3) {
            let at = self.below(edited.len() + 1);
            match self.below(3) {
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

fn added_lines(diff: &git2::Diff<'_>, path: &str) -> Vec<u32> {
    let Some(delta) = diff
        .deltas()
        .position(|delta| delta.new_file().path() == Some(Path::new(path)))
    else {
        return Vec::new();
    };

    let Some(drawn) = git2::Patch::from_diff(diff, delta).unwrap() else {
        return Vec::new();
    };

    let mut added = Vec::new();
    for hunk in 0..drawn.num_hunks() {
        for line in 0..drawn.num_lines_in_hunk(hunk).unwrap() {
            let line = drawn.line_in_hunk(hunk, line).unwrap();
            if line.origin() == '+' {
                added.push(line.new_lineno().unwrap());
            }
        }
    }
    added
}

fn written_lines(found: &LineOrigins, change: UncommittedChange) -> Vec<u32> {
    (1..)
        .zip(found.iter())
        .filter(|(_, origin)| *origin == LineOrigin::Written(change))
        .map(|(line, _)| line)
        .collect()
}

#[test]
fn writes_exactly_the_lines_each_view_draws_as_added() {
    let (_dir, repo) = fixture();
    let mut random = Lcg(577);
    for case in 0..150 {
        let head = random.text();
        let staged = random.edit(&head);
        let working = random.edit(&staged);
        commit_files(&repo, &[("f", Some(&head.concat()))]);
        stage(&repo, &[("f", &staged.concat())]);
        write(&repo, "f", working.concat().as_bytes());

        for ignore_whitespace in [false, true] {
            let options = OriginOptions { ignore_whitespace };
            for context_lines in [0, 1, 3] {
                let view = DiffRequestOptions {
                    context_lines,
                    ignore_whitespace,
                    show_full_file: false,
                };
                let shown = version_of(&repo, ShownFile::WorkingTree, &"f".into())
                    .unwrap()
                    .unwrap();
                let found = line_origins(&shown, options).unwrap();
                let drawn = added_lines(&unstaged_view_diff(&repo, "f", &view).unwrap(), "f");
                assert_eq!(
                    written_lines(&found, UncommittedChange::Unstaged),
                    drawn,
                    "unstaged, case {case}, {view:?}: {head:?} / {staged:?} / {working:?}"
                );

                let shown = version_of(&repo, ShownFile::Index, &"f".into())
                    .unwrap()
                    .unwrap();
                let found = line_origins(&shown, options).unwrap();
                let drawn = added_lines(&staged_diff(&repo, &view).unwrap(), "f");
                assert_eq!(
                    written_lines(&found, UncommittedChange::Staged),
                    drawn,
                    "staged, case {case}, {view:?}: {head:?} / {staged:?}"
                );
            }
        }
    }
}
