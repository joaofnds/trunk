use trunk_git::error::Code;

use crate::commit_actions::fixtures::history::build_two_commit_ctx;
use crate::commit_actions::fixtures::terminal::terminal_git;
use crate::common::context::TestContext;

// --- undo_commit tests ---

#[test]
fn undo_commit_refuses_when_head_is_not_the_commit_it_was_pressed_on() {
    let (ctx, first, second) = build_two_commit_ctx();

    let err = ctx.undo_commit_on(&first).unwrap_err();

    assert_eq!(err.code, Code::UndoStale);
    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), second);
}

#[test]
fn undo_commit_reports_a_head_that_will_not_read_rather_than_a_moved_one() {
    let ctx = TestContext::builder().build();

    let err = ctx
        .undo_commit_on("0000000000000000000000000000000000000000")
        .unwrap_err();

    assert_eq!(err.code, Code::GitUnbornBranch);
}

#[test]
fn undo_commit_captures_message() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("second.txt", "content")
        .with_commit("Undo test subject\n\nUndo test body")
        .build();

    let result = ctx.undo_commit();
    assert!(
        result.is_ok(),
        "undo_commit should succeed: {:?}",
        result.err()
    );
    let undo = result.unwrap();

    // Verify HEAD moved back to initial commit
    ctx.assert_head_message("Initial commit");
    let repo = ctx.repo();
    let head = repo.head().unwrap().target().unwrap();
    assert_eq!(undo.lands_on.oid(), head);
    let undone = repo.find_commit(undo.undone.oid()).unwrap();
    assert_eq!(undone.summary().ok().flatten(), Some("Undo test subject"));
    assert_eq!(undone.parent_id(0).unwrap(), head);
}

#[test]
fn undo_initial_commit_fails() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build();

    let result = ctx.undo_commit();
    assert!(result.is_err(), "undo on initial commit should fail");
    assert_eq!(result.unwrap_err().code, Code::NothingToUndo);
}

#[test]
fn undo_merge_commit_fails() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature change")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("main.txt", "main change")
        .with_commit("Main commit")
        .merge("feature")
        .build();

    let result = ctx.undo_commit();
    assert!(result.is_err(), "undo on merge commit should fail");
    assert_eq!(result.unwrap_err().code, Code::MergeCommit);
}

#[test]
fn undo_takes_back_a_commit_whose_message_is_not_utf8() {
    use std::os::unix::ffi::OsStrExt;
    let (ctx, _, second_oid) = build_two_commit_ctx();
    std::fs::write(ctx.repo_path().join("third.txt"), "latin").unwrap();
    terminal_git(&ctx, &["add".as_ref(), "third.txt".as_ref()]);
    terminal_git(
        &ctx,
        &[
            "-c".as_ref(),
            "i18n.commitEncoding=ISO-8859-1".as_ref(),
            "-c".as_ref(),
            "commit.gpgsign=false".as_ref(),
            "commit".as_ref(),
            "-q".as_ref(),
            "-m".as_ref(),
            std::ffi::OsStr::from_bytes(b"caf\xe9"),
        ],
    );

    ctx.undo_commit().unwrap();

    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), second_oid);
}
