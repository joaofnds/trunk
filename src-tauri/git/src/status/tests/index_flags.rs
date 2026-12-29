use std::fs;

use crate::test_repo::{commit_files, fixture, leave_out, mark_intent_to_add};

pub(super) fn sparse() -> (tempfile::TempDir, git2::Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("kept", Some("1\n")), ("left-out", Some("1\n"))]);
    leave_out(&repo, "left-out");

    (dir, repo)
}

pub(super) fn marked(name: &str, contents: &str) -> (tempfile::TempDir, git2::Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("kept", Some("1\n"))]);
    fs::write(dir.path().join(name), contents).unwrap();
    mark_intent_to_add(&repo, name);

    (dir, repo)
}
