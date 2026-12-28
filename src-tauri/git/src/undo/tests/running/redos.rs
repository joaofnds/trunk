use crate::git_process::on_path;
use crate::test_repo::histories::{TwoCommits, diverged, two_commits};
use crate::test_repo::{TestRepository, git};
use crate::undo::{Undo, undo};

pub(super) fn after_an_undo() -> (TestRepository, Undo) {
    let TwoCommits {
        repository, second, ..
    } = two_commits();
    let undone = undo(&repository.repo(), second, on_path).unwrap();

    (repository, undone)
}

pub(super) fn after_an_undo_that_a_merge_followed() -> (TestRepository, Undo) {
    let repository = diverged();
    let undone = undo(&repository.repo(), repository.id_of("HEAD"), on_path).unwrap();

    git(repository.repo_path(), &["reset", "--hard"]);
    git(
        repository.repo_path(),
        &["merge", "--no-ff", "--no-commit", "feature"],
    );

    (repository, undone)
}
