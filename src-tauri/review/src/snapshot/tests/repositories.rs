use tempfile::TempDir;
use trunk_git::test_repo::{commit_files, fixture};

pub(super) fn repo_with_initial_commit() -> (TempDir, git2::Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("committed.txt", Some("original\n"))]);

    (dir, repo)
}
