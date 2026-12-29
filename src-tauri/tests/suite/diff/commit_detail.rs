mod stashes;
mod two_people;

use trunk_lib::commands::diff::CommitDetail;

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::{head_oid, one_commit};
use stashes::stash_a_staged_file;
use two_people::commit_written_and_committed_by_two;

#[test]
fn a_commits_detail_tells_who_wrote_it_and_who_committed_it() {
    let context = one_commit();
    let parent = head_oid(&context);
    let oid = commit_written_and_committed_by_two(&context, "Fix the parser\n\nIt dropped rows.\n");

    let detail = context.get_commit_detail(&oid.to_string()).unwrap();

    assert_eq!(
        detail,
        CommitDetail {
            oid,
            short_oid: oid.to_string()[..7].to_owned(),
            summary: "Fix the parser".to_owned(),
            body: Some("It dropped rows.".to_owned()),
            message: "Fix the parser\n\nIt dropped rows.\n".to_owned(),
            author_name: "Ada".to_owned(),
            author_email: "Ada@example.invalid".to_owned(),
            author_timestamp: 1_000,
            committer_name: "Lin".to_owned(),
            committer_email: "Lin@example.invalid".to_owned(),
            committer_timestamp: 2_000,
            parent_oids: vec![parent.parse().unwrap()],
            is_stash: false,
        }
    );
}

#[test]
fn a_commits_detail_carries_the_message_as_written() {
    let written = "Fix the parser\nfor empty rows\n\n  It dropped them.\n";
    let context = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit(written)
        .build();

    let detail = context.get_commit_detail(&head_oid(&context)).unwrap();

    assert_eq!(detail.message, written);
}

#[test]
fn a_stash_is_told_from_a_commit() {
    let context = one_commit();
    let stash = stash_a_staged_file(&context);

    let detail = context.get_commit_detail(&stash).unwrap();

    assert!(detail.is_stash);
}

#[test]
fn a_commit_a_stash_was_made_on_is_no_stash() {
    let context = one_commit();
    stash_a_staged_file(&context);

    let detail = context.get_commit_detail(&head_oid(&context)).unwrap();

    assert!(!detail.is_stash);
}

#[test]
fn reading_a_commit_where_nothing_was_stashed_writes_no_stash_log() {
    let context = one_commit();

    context.get_commit_detail(&head_oid(&context)).unwrap();

    assert!(!context.repo().path().join("logs/refs/stash").exists());
}
