use trunk_git::error::Code;
use trunk_git::test_repo::commit_what_is_staged;

use crate::commit_actions::fixtures::history::build_two_commit_ctx;

#[test]
fn undo_commit_refuses_once_the_other_writer_committed() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();

    let err = ctx
        .act_while_another_writer(
            |_| (),
            |repo, ()| commit_what_is_staged(repo),
            || ctx.undo_commit(),
        )
        .expect_err("undo_commit took back the commit made while it waited");

    assert_eq!(err.code, Code::UndoStale);
    assert_eq!(
        ctx.get_head_commit_message().unwrap().message,
        "Committed meanwhile"
    );
    assert_eq!(ctx.resolve_ref("HEAD~1").unwrap(), second_oid);
}

#[test]
fn redo_commit_refuses_once_the_other_writer_moved_head() {
    let (ctx, _first_oid, _second_oid) = build_two_commit_ctx();
    let undo = ctx.undo_commit().unwrap();

    let err = ctx
        .act_while_another_writer(
            |_| (),
            |repo, ()| commit_what_is_staged(repo),
            || ctx.redo_commit(undo),
        )
        .expect_err("redo_commit moved the branch off the commit made meanwhile");

    assert_eq!(err.code, Code::RedoStale);
}
