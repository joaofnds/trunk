use std::fs;

use crate::test_repo::TestRepository;

/// `item` is a new file where HEAD has a folder. Another name comes before the folder's
/// files, since libgit2 drops them to make room when they are the first in the index.
pub(super) fn with_a_file_in_a_folders_place() -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("a name that sorts first", "")
        .with_file("item/nested", "original")
        .with_commit("base")
        .build();
    let item = repository.repo_path().join("item");
    fs::remove_dir_all(&item).unwrap();
    fs::write(&item, "new").unwrap();

    repository
}
