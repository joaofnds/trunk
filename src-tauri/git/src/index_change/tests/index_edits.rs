use std::fs::File;
use std::path::Path;

use git2::{Index, Repository};

use crate::error::TrunkError;
use crate::test_repo::stage;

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
    let index = Repository::open(repo.path()).unwrap().index().unwrap();
    let entry = index.get_path(Path::new(name), 0).unwrap();

    String::from_utf8(repo.find_blob(entry.id).unwrap().content().to_vec()).unwrap()
}
