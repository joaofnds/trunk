mod fixtures;
mod names;
mod over_uncommitted_changes;

use super::create;
use crate::error::Code;
use crate::test_repo::TestRepository;
use crate::test_repo::checkouts::REFUSING_EDITS;
use crate::test_repo::histories::{TwoCommits, one_commit, two_commits};

#[test]
fn the_new_branch_starts_at_head_and_is_checked_out() {
    let repository = one_commit();

    create(&repository.repo(), "topic", None, REFUSING_EDITS).unwrap();

    repository.assert_head_at("topic");
    assert_eq!(repository.id_of("topic"), repository.id_of("main"));
}

#[test]
fn the_new_branch_starts_at_the_commit_asked_for() {
    let TwoCommits {
        repository, first, ..
    } = two_commits();

    create(&repository.repo(), "topic", Some(first), REFUSING_EDITS).unwrap();

    repository.assert_head_at("topic");
    assert_eq!(repository.id_of("topic"), first);
}

#[test]
fn one_created_before_the_first_commit_is_the_branch_that_commit_makes() {
    let repository = TestRepository::new_empty();

    create(&repository.repo(), "topic", None, REFUSING_EDITS).unwrap();

    let repo = repository.repo();
    let head = repo.find_reference("HEAD").unwrap();
    assert_eq!(head.symbolic_target(), Ok(Some("refs/heads/topic")));
}

#[test]
fn the_new_branch_tracks_nothing_where_the_user_has_git_track_every_start() {
    let repository = one_commit();
    repository.set_config(&[("branch.autoSetupMerge", "always")]);

    create(&repository.repo(), "topic", None, REFUSING_EDITS).unwrap();

    assert_eq!(repository.branch_settings("topic"), []);
}
