use super::{create, delete};
use crate::error::Code;
use crate::tag_name::TagName;
use crate::test_repo::histories::{TwoCommits, two_commits};

fn name() -> TagName {
    "v1.0.0".parse().unwrap()
}

#[test]
fn a_tag_names_the_commit_it_was_made_on_and_keeps_its_message() {
    let TwoCommits {
        repository, first, ..
    } = two_commits();

    create(&repository.repo(), first, &name(), "Release 1.0").unwrap();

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

    create(&repository.repo(), second, &name(), "").unwrap();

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
    create(&repository.repo(), second, &name(), "first").unwrap();

    let err = create(&repository.repo(), second, &name(), "second").unwrap_err();

    assert_eq!(err.code, Code::GitExists);
}

#[test]
fn a_deleted_tag_is_gone() {
    let TwoCommits {
        repository, second, ..
    } = two_commits();
    create(&repository.repo(), second, &name(), "to delete").unwrap();

    delete(&repository.repo(), &name()).unwrap();

    assert!(
        repository
            .repo()
            .find_reference("refs/tags/v1.0.0")
            .is_err()
    );
}
