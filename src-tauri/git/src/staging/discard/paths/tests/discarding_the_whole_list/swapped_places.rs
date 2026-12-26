use std::fs;

use crate::staging::discard::paths::tests::fixtures::committed;
use crate::test_repo::TestRepository;

pub(super) fn with_a_file_in_the_folders_place() -> TestRepository {
    let repository = committed("item/child", "committed");
    let item = repository.repo_path().join("item");
    fs::remove_dir_all(&item).unwrap();
    fs::write(item, "new").unwrap();

    repository
}
