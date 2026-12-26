use git2::Repository;
use tempfile::TempDir;

use crate::test_repo::{commit_files, fixture, replace_with_a_link, stage_link};

pub(super) fn pointed_elsewhere() -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage_link(&repo, "a", "one");
    commit_files(&repo, &[]);
    replace_with_a_link(&repo, "a", "two");

    (dir, repo)
}
