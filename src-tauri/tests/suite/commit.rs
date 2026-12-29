use trunk_git::error::Code;
use trunk_git::test_repo::{by, commit_files_as};

use crate::common::context::TestContext;

#[test]
fn the_message_an_amend_starts_from_is_the_one_heads_commit_was_written_with() {
    let context = TestContext::new_empty();
    commit_files_as(
        &context.repo(),
        &[("file.txt", Some("hello"))],
        &by("Mia", 100),
        "Subject\nin two lines\n\nBody text",
    );

    let head = context.get_head_commit_message().unwrap();

    assert_eq!(head.oid, context.id_of("HEAD"));
    assert_eq!(head.message, "Subject\nin two lines\n\nBody text");
}

#[test]
fn an_amend_before_the_first_commit_is_refused_in_trunks_own_words() {
    let context = TestContext::new_empty();

    let refused = context.get_head_commit_message().unwrap_err();

    assert_eq!(refused.code, Code::UnbornBranch);
    assert_eq!(refused.message, "There is no commit to amend yet.");
}
