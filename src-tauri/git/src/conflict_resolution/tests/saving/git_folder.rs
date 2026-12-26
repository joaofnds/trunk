use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;

use crate::test_repo::TestRepository;

pub(super) fn names_in_the_git_folder(repository: &TestRepository) -> BTreeSet<OsString> {
    fs::read_dir(repository.repo().path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect()
}
