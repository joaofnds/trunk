use std::fmt::Write as _;
use std::fs;
use std::fs::File;
use std::path::Path;

use git2::{Diff, Repository};

use super::FILE;
use crate::test_repo::{commit_files, fixture};

/// Enough text to span many pages of memory, so emptying the file takes pages away.
pub(super) fn long_text() -> String {
    let mut text = String::new();
    for line in 0..20_000 {
        writeln!(text, "line {line}").unwrap();
    }

    text
}

pub(super) fn with_an_unstaged_file(text: &str) -> (tempfile::TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[(FILE, Some("before\n"))]);
    fs::write(dir.path().join(FILE), text).unwrap();

    (dir, repo)
}

pub(super) fn added_while_emptying(diff: &Diff<'_>, path: &Path) -> String {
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
