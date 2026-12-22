use std::fmt::Write as _;
use std::fs::{self, File};
use std::path::Path;

use git2::{Diff, DiffOptions, Repository};

use super::{index_to_working_tree, tree_to_working_tree};
use crate::test_repo::{commit_files, fixture};

const FILE: &str = "rewritten.txt";

/// Enough text to span many pages of memory, so emptying the file takes pages away.
fn long_text() -> String {
    let mut text = String::new();
    for line in 0..20_000 {
        writeln!(text, "line {line}").unwrap();
    }

    text
}

fn with_an_unstaged_file(text: &str) -> (tempfile::TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[(FILE, Some("before\n"))]);
    fs::write(dir.path().join(FILE), text).unwrap();

    (dir, repo)
}

/// The text `diff` adds when the file at `path` is emptied as soon as its first hunk
/// is reached.
fn added_while_emptying(diff: &Diff<'_>, path: &Path) -> String {
    let mut added = String::new();
    diff.foreach(
        &mut |_, _| true,
        None,
        Some(&mut |_, _| File::create(path).is_ok()),
        Some(&mut |_, _, line| {
            if line.origin() == '+' {
                added.push_str(std::str::from_utf8(line.content()).unwrap());
            }
            true
        }),
    )
    .unwrap();

    added
}

mod when_the_file_is_emptied_while_it_is_read {
    use super::*;

    #[test]
    fn the_unstaged_diff_shows_the_text_it_started_from() {
        let text = long_text();
        let (dir, repo) = with_an_unstaged_file(&text);
        let diff = index_to_working_tree(&repo, &mut DiffOptions::new()).unwrap();

        let added = added_while_emptying(&diff, &dir.path().join(FILE));

        assert_eq!(added, text);
    }

    #[test]
    fn the_diff_against_a_commit_shows_the_text_it_started_from() {
        let text = long_text();
        let (dir, repo) = with_an_unstaged_file(&text);
        let head = repo.head().unwrap().peel_to_tree().unwrap();
        let diff = tree_to_working_tree(&repo, Some(&head), &mut DiffOptions::new()).unwrap();

        let added = added_while_emptying(&diff, &dir.path().join(FILE));

        assert_eq!(added, text);
    }
}
