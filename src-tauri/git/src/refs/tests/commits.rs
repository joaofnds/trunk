use git2::{Oid, Repository, Signature};
use tempfile::TempDir;

use super::COMMITTED_AT;
use crate::test_repo::{by, commit_files_as, head_commit};

pub(super) fn signature() -> Signature<'static> {
    by("Fixture", COMMITTED_AT)
}

pub(super) fn commit_file(repo: &Repository, name: &str, contents: &str) -> Oid {
    commit_files_as(repo, &[(name, Some(contents))], &signature(), name);

    head_commit(repo)
}

pub(super) fn tag_annotated(repo: &Repository, name: &str, commit: Oid) {
    let target = repo.find_object(commit, None).unwrap();
    repo.tag(name, &target, &signature(), "annotated", false)
        .unwrap();
}

pub(super) fn tag_tree_of(repo: &Repository, name: &str, commit: Oid) {
    let tree = repo.find_commit(commit).unwrap().tree().unwrap();
    repo.tag_lightweight(name, tree.as_object(), false).unwrap();
}

pub(super) fn fixture_on_main() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    repo.set_head("refs/heads/main").unwrap();

    (dir, repo)
}
