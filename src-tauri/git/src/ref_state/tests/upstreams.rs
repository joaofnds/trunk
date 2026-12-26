use git2::{BranchType, Oid, Repository};
use tempfile::TempDir;

use crate::test_repo::{commit_files, fixture, head_commit};

pub(super) fn repository_with_two_upstream_destinations() -> (TempDir, Repository) {
    let (directory, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("first\n"))]);
    let first = head_commit(&repo);
    commit_files(&repo, &[("a.txt", Some("second\n"))]);
    let second = head_commit(&repo);
    for (name, target) in [
        ("refs/heads/main", second),
        ("refs/remotes/origin/main", first),
        ("refs/remotes/alternate/main", second),
    ] {
        repo.reference(name, target, true, "fixture").unwrap();
    }

    repo.remote("origin", "file:///unused-fixture-remote")
        .unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("branch.main.remote", "origin").unwrap();
    config
        .set_str("branch.main.merge", "refs/heads/main")
        .unwrap();

    (directory, repo)
}

pub(super) fn upstream_of_main(repo: &Repository) -> Option<Oid> {
    repo.find_branch("main", BranchType::Local)
        .unwrap()
        .upstream()
        .unwrap()
        .get()
        .target()
}
