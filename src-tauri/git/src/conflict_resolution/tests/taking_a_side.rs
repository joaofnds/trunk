mod offers;

use std::path::Path;

use super::fixture::{
    conflicted_between, conflicted_under_a_name_that_is_not_utf8, deleted_on_the_incoming_side,
    record_every_side_as,
};
use crate::conflict_resolution::can_take_sides;
use crate::error::Code;
use crate::test_repo::delete_loose_object;
use crate::test_repo::lookalikes::NOT_UTF8;
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use offers::is_offered;

#[test]
fn is_offered_for_text() {
    assert!(is_offered(&merge_stopped_on_a_conflict(), "file.txt"));
}

#[test]
fn is_offered_for_a_name_that_is_not_utf8() {
    assert!(is_offered(
        &conflicted_under_a_name_that_is_not_utf8(),
        NOT_UTF8
    ));
}

#[test]
fn is_not_offered_for_a_file_with_no_conflict() {
    assert!(!is_offered(&merge_stopped_on_a_conflict(), "absent.txt"));
}

#[test]
fn is_not_offered_under_another_case_of_the_name() {
    let repository = merge_stopped_on_a_conflict();
    repository.set_config(&[("core.ignoreCase", "true")]);

    assert!(!is_offered(&repository, "FILE.txt"));
}

#[test]
fn is_not_offered_for_a_binary_file() {
    let repository = conflicted_between(["base\0", "ours\0", "theirs\0"]);

    assert!(!is_offered(&repository, "file.txt"));
}

#[test]
fn is_not_offered_for_links() {
    let repository = merge_stopped_on_a_conflict();
    record_every_side_as(&repository, 0o120_000);

    assert!(!is_offered(&repository, "file.txt"));
}

#[test]
fn is_not_offered_for_a_file_one_side_deleted() {
    assert!(!is_offered(&deleted_on_the_incoming_side(), "file.txt"));
}

#[test]
fn is_an_error_where_git_lost_a_side() {
    let repository = merge_stopped_on_a_conflict();
    let index = repository.repo().index().unwrap();
    let incoming = index.get_path(Path::new("file.txt"), 3).unwrap();
    delete_loose_object(&repository.repo(), incoming.id);

    let error = can_take_sides(&repository.repo(), &"file.txt".into()).unwrap_err();

    assert_eq!(error.code, Code::GitNotFound);
}
