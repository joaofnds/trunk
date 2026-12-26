use git2::{Oid, Repository};
use tempfile::TempDir;

use crate::index_entry::index_entry;
use crate::test_repo::{commit_files, fixture};

pub(super) fn with_a_commit_in_a_submodule() -> (TempDir, Repository, Oid) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    let inner = Repository::init(dir.path().join("inner")).unwrap();
    commit_files(&inner, &[("b", Some("1\n"))]);
    let first = inner.head().unwrap().target().unwrap();
    commit_files(&inner, &[("b", Some("2\n"))]);

    (dir, repo, first)
}

pub(super) fn stage_submodule_at(repo: &Repository, commit: Oid) {
    let mut index = repo.index().unwrap();
    index
        .add(&index_entry(
            b"inner",
            commit,
            git2::FileMode::Commit.into(),
        ))
        .unwrap();
    index.write().unwrap();
}
