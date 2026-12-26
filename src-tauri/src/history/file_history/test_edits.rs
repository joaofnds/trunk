use std::path::Path;

use git2::{Oid, Repository};
use trunk_git::test_repo::{by, commit_files_as, head_commit};

pub(super) fn committed(repo: &Repository, text: &str) -> Oid {
    commit_files_as(repo, &[("a.txt", Some(text))], &by("Mia", 100), "One");
    head_commit(repo)
}

pub(super) fn write(dir: &Path, path: &str, text: &str) {
    std::fs::write(dir.join(path), text).unwrap();
}
