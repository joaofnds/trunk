use std::path::Path;

use git2::{ErrorCode, ObjectType, Repository};
use tempfile::TempDir;

use crate::test_repo::{commit_files, fixture};
use crate::tree_entry::at;

pub(super) fn with_a_guide() -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    std::fs::create_dir(dir.path().join("docs")).unwrap();
    commit_files(&repo, &[("docs/guide.md", Some("text"))]);

    (dir, repo)
}

pub(super) fn kind_at(repo: &Repository, path: &str) -> Result<Option<ObjectType>, ErrorCode> {
    let tree = repo.head().unwrap().peel_to_tree().unwrap();

    at(&tree, Path::new(path))
        .map(|entry| entry.map(|entry| entry.kind().unwrap()))
        .map_err(|error| error.code())
}
