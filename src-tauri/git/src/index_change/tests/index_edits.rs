use std::fs::File;
use std::path::Path;

use git2::{Index, Repository};

use crate::error::TrunkError;
use crate::test_repo::{stage, staged_bytes};

pub(super) fn stage_in_the_same_tick(repo: &Repository, files: &[(&str, &str)]) {
    let index = repo.path().join("index");
    let replaced = index.metadata().unwrap();

    stage(repo, files);

    let written = File::options().write(true).open(&index).unwrap();
    written.set_modified(replaced.modified().unwrap()).unwrap();
    assert_eq!(written.metadata().unwrap().len(), replaced.len());
}

pub(super) fn put(
    repo: &Repository,
    index: &mut Index,
    name: &str,
    text: &str,
) -> Result<(), TrunkError> {
    let mut entry = index.get_path(Path::new(name), 0).unwrap();
    entry.id = repo.blob(text.as_bytes())?;

    Ok(index.add(&entry)?)
}

pub(super) fn staged(repo: &Repository, name: &str) -> String {
    let another = Repository::open(repo.path()).unwrap();

    String::from_utf8(staged_bytes(&another, name).unwrap()).unwrap()
}
