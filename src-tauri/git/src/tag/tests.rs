mod tag_names;

use super::{create, delete};
use crate::error::Code;
use crate::test_repo::histories::{TwoCommits, two_commits};
use tag_names::release_name;

#[test]
fn a_tag_names_the_commit_it_was_made_on_and_keeps_its_message() {
    let TwoCommits {
        repository, first, ..
    } = two_commits();

    create(&repository.repo(), first, &release_name(), "Release 1.0").unwrap();

    let repo = repository.repo();
    let tag = repo
        .find_reference("refs/tags/v1.0.0")
        .unwrap()
        .peel_to_tag()
        .unwrap();
    assert_eq!(tag.target_id(), first.oid());
    assert_eq!(tag.message().unwrap(), Some("Release 1.0"));
}

#[test]
fn a_tag_made_with_no_message_takes_its_own_name_for_one() {
    let TwoCommits {
        repository, second, ..
    } = two_commits();

    create(&repository.repo(), second, &release_name(), "").unwrap();

    let repo = repository.repo();
    let tag = repo
        .find_reference("refs/tags/v1.0.0")
        .unwrap()
        .peel_to_tag()
        .unwrap();
    assert_eq!(tag.message().unwrap(), Some("v1.0.0"));
}

#[test]
fn a_name_already_taken_is_refused() {
    let TwoCommits {
        repository, second, ..
    } = two_commits();
    create(&repository.repo(), second, &release_name(), "first").unwrap();

    let refused = create(&repository.repo(), second, &release_name(), "second").unwrap_err();

    assert_eq!(
        (refused.code, refused.message.as_str()),
        (Code::TagExists, "A tag named 'v1.0.0' already exists")
    );
}

#[test]
fn a_deleted_tag_is_gone() {
    let TwoCommits {
        repository, second, ..
    } = two_commits();
    create(&repository.repo(), second, &release_name(), "to delete").unwrap();

    delete(&repository.repo(), &release_name()).unwrap();

    assert!(
        repository
            .repo()
            .find_reference("refs/tags/v1.0.0")
            .is_err()
    );
}
