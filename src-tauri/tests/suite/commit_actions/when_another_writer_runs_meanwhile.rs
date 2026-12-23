//! Each git action run while another writer holds the repository: that writer read
//! before the action started, and writes once the action waits for it.

use trunk_git::error::Code;
use trunk_lib::operation::reset::ResetMode;

use crate::commit_actions::fixtures::history::build_two_commit_ctx;
use crate::common::context::TestContext;
use crate::common::drivers::commit::commit_what_is_staged;
use crate::common::drivers::staging::stage_path;

fn head(ctx: &TestContext) -> String {
    ctx.resolve_ref("HEAD").unwrap()
}

#[test]
fn cherry_pick_refuses_once_the_other_writer_staged_a_file() {
    let (mut ctx, first_oid, second_oid) = build_two_commit_ctx();
    ctx.reset_to_commit(&first_oid, ResetMode::Hard).unwrap();

    let err = ctx
        .act_while_another_writer_stages("a.txt", |ctx| ctx.cherry_pick(&second_oid).map(drop))
        .expect_err("cherry_pick ran over a staged file");

    assert_eq!(err.code, Code::CherryPickError);
    assert_eq!(head(&ctx), first_oid);
    assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
}

#[test]
fn cherry_pick_of_a_change_head_already_has_ends_the_pick_before_the_next_writer() {
    let mut ctx = TestContext::builder()
        .with_file("f.txt", "a\n")
        .with_commit("Initial commit")
        .with_branch("side")
        .checkout("side")
        .with_file("f.txt", "b\n")
        .with_commit("Side change")
        .checkout("main")
        .with_file("f.txt", "b\n")
        .with_commit("Same change on main")
        .build();
    let side_oid = ctx.resolve_ref("side").unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "a.txt").unwrap();

    let err = ctx
        .act_then_another_writer_at_release(
            |repo| stage_path(repo, "a.txt"),
            |ctx| ctx.cherry_pick(&side_oid).map(drop),
        )
        .expect_err("a pick HEAD already has reported success");

    assert_eq!(err.code, Code::CherryPickEmpty);
    assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
}

#[test]
fn revert_commit_begin_refuses_once_the_other_writer_staged_a_file() {
    let (mut ctx, _first_oid, second_oid) = build_two_commit_ctx();

    let err = ctx
        .act_while_another_writer_stages("a.txt", |ctx| {
            ctx.revert_commit_begin(&second_oid).map(drop)
        })
        .expect_err("revert_commit_begin ran over a staged file");

    assert_eq!(err.code, Code::StagedChanges);
    assert!(!ctx.repo_path().join(".git").join("REVERT_HEAD").exists());
    assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
}

#[test]
fn revert_continue_commits_the_file_the_other_writer_staged_first() {
    let (mut ctx, _first_oid, second_oid) = build_two_commit_ctx();
    ctx.revert_commit_begin(&second_oid).unwrap();

    ctx.act_while_another_writer_stages("a.txt", |ctx| {
        ctx.revert_continue("Revert \"Second commit\"").map(drop)
    })
    .expect("revert_continue failed");

    ctx.assert_head_has_file("a.txt");
    assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
}

#[test]
fn revert_abort_leaves_nothing_of_the_revert_staged() {
    let (mut ctx, _first_oid, second_oid) = build_two_commit_ctx();
    ctx.revert_commit_begin(&second_oid).unwrap();

    ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.revert_abort().map(drop))
        .expect("revert_abort failed");

    assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
}

#[test]
fn reset_to_commit_sets_the_index_after_the_other_writer_staged() {
    let (mut ctx, first_oid, _second_oid) = build_two_commit_ctx();

    ctx.act_while_another_writer_stages("a.txt", |ctx| {
        ctx.reset_to_commit(&first_oid, ResetMode::Mixed).map(drop)
    })
    .expect("reset_to_commit failed");

    assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
}

#[test]
fn undo_commit_refuses_once_the_other_writer_committed() {
    let (mut ctx, _first_oid, second_oid) = build_two_commit_ctx();

    let err = ctx
        .act_while_another_writer(
            |_| (),
            |repo, ()| commit_what_is_staged(repo),
            |ctx| ctx.undo_commit(),
        )
        .expect_err("undo_commit took back the commit made while it waited");

    assert_eq!(err.code, Code::UndoStale);
    assert_eq!(
        ctx.get_head_commit_message().unwrap().subject,
        "Committed meanwhile"
    );
    assert_eq!(ctx.resolve_ref("HEAD~1").unwrap(), second_oid);
}

#[test]
fn redo_commit_refuses_once_the_other_writer_moved_head() {
    let (mut ctx, _first_oid, _second_oid) = build_two_commit_ctx();
    let undo = ctx.undo_commit().unwrap();

    let err = ctx
        .act_while_another_writer(
            |_| (),
            |repo, ()| commit_what_is_staged(repo),
            |ctx| ctx.redo_commit(undo),
        )
        .expect_err("redo_commit moved the branch off the commit made meanwhile");

    assert_eq!(err.code, Code::RedoStale);
}
