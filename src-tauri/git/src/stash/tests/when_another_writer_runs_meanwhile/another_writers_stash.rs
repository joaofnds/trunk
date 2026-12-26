use git2::Repository;

use crate::stash::tests::fixture::stashes;
use crate::test_repo::{TestRepository, by, stage};

pub(super) fn stash_as_another_git(repo: &mut Repository) {
    stage(repo, &[("saved.txt", "saved.txt")]);
    repo.stash_save(&by("Leo", 100), "saved meanwhile", None)
        .unwrap();
}

pub(super) fn assert_only_the_stash_saved_meanwhile_is_left(repository: &TestRepository) {
    let messages: Vec<_> = stashes(repository)
        .into_iter()
        .map(|stash| stash.message)
        .collect();

    assert_eq!(messages, ["On main: saved meanwhile"]);
}
