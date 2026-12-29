use std::fs;

use git2::{Oid, Repository};
use tempfile::TempDir;

use crate::test_repo::{commit_files, fixture, head_commit, stage};

/// # Panics
///
/// When the temporary directory or any git write fails.
#[must_use]
pub fn with_three_revs() -> (TempDir, Repository, Oid) {
    let (dir, repo) = fixture();

    commit_files(&repo, &[("doc.md", Some("committed"))]);
    stage(&repo, &[("doc.md", "staged")]);
    fs::write(dir.path().join("doc.md"), b"workdir").unwrap();

    let committed = head_commit(&repo);

    (dir, repo, committed)
}
