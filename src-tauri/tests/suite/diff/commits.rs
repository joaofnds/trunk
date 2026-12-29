use trunk_git::error::Code;
use trunk_git::status::Change;

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::{head_oid, one_commit};
use crate::diff::fixtures::drawn::drawn;
use crate::diff::fixtures::edits::committed_edit;

#[test]
fn a_commits_diff_shows_the_line_it_replaced_and_the_line_it_wrote() {
    let context = committed_edit("a.txt", "one\n", "two\n");

    let diff = context
        .diff_commit_file(&head_oid(&context), "a.txt")
        .unwrap();

    assert_eq!(drawn(&diff), "-one\n+two\n");
}

#[test]
fn a_root_commit_shows_its_file_as_added() {
    let context = one_commit();

    let file = context
        .diff_commit_file(&head_oid(&context), "README.md")
        .unwrap();

    assert_eq!(file.status, Some(Change::New));
}

#[test]
fn a_file_of_a_commit_that_does_not_exist_is_refused() {
    let context = TestContext::new_empty();

    let refused = context.diff_commit_file(&"0".repeat(40), "missing.rs");

    assert_eq!(
        refused.map_err(|error| error.code).err(),
        Some(Code::GitNotFound)
    );
}
