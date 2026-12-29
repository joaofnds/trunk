use std::fs;
use std::fs::File;

use crate::conflict_resolution::tests::fixture::save;
use crate::error::Code;
use crate::test_repo::TestRepository;
use crate::test_repo::stops::merge_stopped_on_a_conflict;

pub(super) fn saved_but_not_staged() -> (TestRepository, String) {
    let repository = merge_stopped_on_a_conflict();
    let lock = repository.repo().path().join("index.lock");
    File::create_new(&lock).unwrap();

    let refused = save(&repository, "file.txt", "first draft").unwrap_err();
    fs::remove_file(lock).unwrap();

    assert_eq!(refused.code, Code::GitLocked);

    (repository, refused.working_revision.unwrap())
}
