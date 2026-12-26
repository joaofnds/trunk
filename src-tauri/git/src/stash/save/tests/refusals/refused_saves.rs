use std::path::Path;

use crate::error::{Code, TrunkError};
use crate::stash::save_staged;
use crate::stash::tests::fixture::stashes;
use crate::test_repo::TestRepository;

pub(super) fn refusal(repository: &TestRepository) -> TrunkError {
    save_staged(&repository.repo(), "wip").unwrap_err()
}

pub(super) fn assert_refused_and_left_staged(repository: &TestRepository) {
    let refused = refusal(repository);

    assert_eq!(refused.code, Code::Unsupported);
    assert_eq!(stashes(repository), []);
    repository.assert_file_staged("module");
}

pub(super) fn unstage_path(repository: &TestRepository, name: &str) {
    let mut index = repository.repo().index().unwrap();
    index.remove_path(Path::new(name)).unwrap();
    index.write().unwrap();
}
