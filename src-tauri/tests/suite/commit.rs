use trunk_git::error::Code;
use trunk_git::test_repo::{by, commit_files_as};

use crate::common::context::TestContext;

#[test]
fn the_message_an_amend_starts_from_is_the_one_heads_commit_was_written_with() {
    let ctx = TestContext::new_empty();
    commit_files_as(
        &ctx.repo(),
        &[("file.txt", Some("hello"))],
        &by("Mia", 100),
        "Subject\nin two lines\n\nBody text",
    );

    let head = ctx.get_head_commit_message().unwrap();

    assert_eq!(head.oid, ctx.id_of("HEAD"));
    assert_eq!(head.message, "Subject\nin two lines\n\nBody text");
}

#[test]
fn an_amend_before_the_first_commit_is_refused_in_trunks_own_words() {
    let ctx = TestContext::new_empty();

    let refused = ctx.get_head_commit_message().unwrap_err();

    assert_eq!(refused.code, Code::UnbornBranch);
    assert_eq!(refused.message, "There is no commit to amend yet.");
}
