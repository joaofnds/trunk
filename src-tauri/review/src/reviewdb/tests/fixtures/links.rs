use std::fs;
use std::os::unix::fs::symlink;

use crate::test_context::TestContext;
use crate::test_review::ReviewRepo;

pub(crate) fn repo_tracking_a_file_in_a_folder(contents: &str) -> ReviewRepo {
    ReviewRepo::over(
        TestContext::builder()
            .with_file("alias/private", contents)
            .with_commit("c1")
            .build(),
    )
}

/// Turns the folder of [`repo_tracking_a_file_in_a_folder`] into a link to `.git`, which
/// holds a `private` of its own.
pub(crate) fn link_the_folder_into_git(repo: &ReviewRepo, private: &str) {
    let root = repo.context.repo_path();

    fs::remove_file(root.join("alias/private")).unwrap();
    fs::remove_dir(root.join("alias")).unwrap();
    fs::write(root.join(".git/private"), private).unwrap();
    symlink(".git", root.join("alias")).unwrap();
}
