use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use crate::test_repo::histories::one_commit;
use crate::test_repo::{TestRepository, by, commit_index, stage_path};

/// HEAD holds `file.txt` as a link to `target`.
pub(super) fn with_a_link_to(target: impl AsRef<Path>) -> TestRepository {
    let repository = one_commit();
    let link = repository.repo_path().join("file.txt");
    fs::remove_file(&link).unwrap();
    symlink(target, link).unwrap();
    let repo = repository.repo();
    stage_path(&repo, "file.txt");
    commit_index(&repo, &by("Mia", 100), "make it a link");

    repository
}

pub(super) fn target_of(repository: &TestRepository) -> std::path::PathBuf {
    fs::read_link(repository.repo_path().join("file.txt")).unwrap()
}
