use git2::Repository;
use tempfile::TempDir;

use crate::test_repo::{commit_files, fixture, replace_with_a_link};

pub(super) fn replaced_by_a_link() -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
    replace_with_a_link(&repo, "a", "elsewhere");

    (dir, repo)
}
