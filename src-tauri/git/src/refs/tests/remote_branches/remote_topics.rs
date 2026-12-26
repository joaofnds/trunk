use git2::{Oid, Repository};
use tempfile::TempDir;

use crate::refs::tests::commits::{commit_file, fixture_on_main};

pub(super) fn repo_with_remote_fetching(
    remote: &str,
    fetch: &str,
    tracking: &str,
) -> (TempDir, Repository, Oid) {
    let (dir, repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    repo.remote_with_fetch(remote, "file:///nowhere", fetch)
        .unwrap();
    repo.reference(tracking, tip, false, "fetch").unwrap();

    (dir, repo, tip)
}

pub(super) fn repo_with_remote_topic(remote: &str) -> (TempDir, Repository, Oid) {
    repo_with_remote_fetching(
        remote,
        &format!("+refs/heads/*:refs/remotes/{remote}/*"),
        &format!("refs/remotes/{remote}/topic"),
    )
}

pub(super) fn point(repo: &Repository, name: &str, target: &str) {
    repo.reference_symbolic(name, target, false, "fixture")
        .unwrap();
}
