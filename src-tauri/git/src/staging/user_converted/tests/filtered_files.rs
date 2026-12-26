use git2::Repository;
use tempfile::TempDir;

use crate::test_repo::{commit_files, fixture, staged_bytes};

pub(super) fn hiding_keys_with(clean: &str) -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[(".gitattributes", Some("*.key filter=hide\n"))]);
    let mut config = repo.config().unwrap();
    config.set_str("filter.hide.clean", clean).unwrap();
    config.set_bool("filter.hide.required", true).unwrap();

    (dir, repo)
}

pub(super) fn staged_text(repo: &Repository, path: &str) -> Option<String> {
    staged_bytes(repo, path).map(|bytes| String::from_utf8(bytes).unwrap())
}

pub(super) fn another_git(repo: &Repository) -> Repository {
    Repository::open(repo.workdir().unwrap()).unwrap()
}
