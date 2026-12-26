use std::fs;
use std::path::Path;

use git2::Repository;

use crate::test_repo::commit_files;

pub(super) fn nested_repository(parent: &Path) -> git2::Oid {
    let nested = Repository::init(parent.join("nested")).unwrap();
    fs::write(parent.join("nested/inside"), "1\n").unwrap();
    commit_files(&nested, &[("inside", Some("1\n"))]);

    nested.head().unwrap().target().unwrap()
}

pub(super) fn staged_commit(repo: &Repository) -> Option<(git2::Oid, u32)> {
    let index = repo.index().unwrap();
    let entry = index.get_path(Path::new("nested"), 0)?;

    Some((entry.id, entry.mode))
}
