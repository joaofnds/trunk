use crate::git_process;
use crate::staging::stage_paths;
use crate::test_repo::{TestRepository, replace_with_a_directory};

/// `item` is a file in HEAD and a folder in the index. Another name comes before it, since
/// libgit2 drops the folder's files to make room when they are the first in the index.
pub(super) fn with_a_folder_staged_in_a_files_place() -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("a name that sorts first", "")
        .with_file("item", "original")
        .with_commit("base")
        .build();
    let repo = repository.repo();
    replace_with_a_directory(&repo, "item");
    stage_paths(&repo, &["item", "item/nested"], git_process::on_path).unwrap();

    repository
}
