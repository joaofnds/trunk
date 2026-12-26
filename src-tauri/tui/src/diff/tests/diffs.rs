use std::fs;

use trunk_git::diff::Origin;
use trunk_git::test_repo::{fixture, stage};

use crate::diff::FileDiff;
use crate::fixture::{commit_files, diff_line as line, hunk};

pub(super) fn two_hunks() -> FileDiff {
    FileDiff {
        binary: false,
        hunks: vec![
            hunk(
                "@@ -4,2 +4,2 @@",
                4,
                vec![
                    line(Origin::Context, "four", Some(4), Some(4)),
                    line(Origin::Delete, "old", Some(5), None),
                    line(Origin::Add, "new", None, Some(5)),
                    line(Origin::NoNewline, "", None, None),
                ],
            ),
            hunk(
                "@@ -20 +20 @@",
                20,
                vec![line(Origin::Context, "twenty", Some(20), Some(20))],
            ),
        ],
    }
}

pub(super) fn changed_on_both_sides() -> (tempfile::TempDir, git2::Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\n"))], "first");
    stage(&repo, &[("a", "staged\n")]);
    fs::write(dir.path().join("a"), "unstaged\n").unwrap();

    (dir, repo)
}
