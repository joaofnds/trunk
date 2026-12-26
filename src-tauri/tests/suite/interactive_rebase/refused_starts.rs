use trunk_git::error::Code;
use trunk_lib::operation::interactive_rebase::RebaseAction;
use trunk_lib::operation::interactive_rebase::RebaseStartResult;

use crate::common::context::TestContext;
use crate::interactive_rebase::fixtures::history::four_commit_ctx;
use crate::interactive_rebase::fixtures::history::make_three_commit_ctx;
use crate::interactive_rebase::fixtures::history::without_commit_signing;
use crate::interactive_rebase::fixtures::reading::assert_nothing_moved;
use crate::interactive_rebase::fixtures::reading::head_of_main;
use crate::interactive_rebase::fixtures::reading::oid_of;
use crate::interactive_rebase::fixtures::reading::oids_oldest_first;
use crate::interactive_rebase::fixtures::todo_rows::todo;

fn commit_from_elsewhere(ctx: &TestContext, summary: &str) {
    let repo = ctx.repo();
    let workdir = repo.workdir().unwrap().to_path_buf();
    std::fs::write(workdir.join("elsewhere.txt"), summary).unwrap();
    let mut index = repo.index().unwrap();
    index
        .add_path(std::path::Path::new("elsewhere.txt"))
        .unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    let sig = git2::Signature::now("Test User", "test@example.com").unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, summary, &tree, &[&parent])
        .unwrap();
}

#[test]
fn a_rebase_that_stops_reports_the_stop_not_a_completion() {
    let ctx = TestContext::builder()
        .with_file("g.txt", "one\n")
        .with_commit("G1 commit")
        .with_file("g.txt", "two\n")
        .with_commit("G2 commit")
        .with_file("g.txt", "three\n")
        .with_commit("G3 commit")
        .build();
    without_commit_signing(&ctx);
    let oids = oids_oldest_first(&ctx);

    let outcome = ctx
        .start_interactive_rebase(
            Some(oids[0].into()),
            &[
                todo(oids[1], RebaseAction::Drop, None),
                todo(oids[2], RebaseAction::Pick, None),
            ],
        )
        .expect("a stopped rebase reports the pause, not an error");

    assert_eq!(outcome, RebaseStartResult::Stopped);
    assert!(
        ctx.repo().path().join("rebase-merge/stopped-sha").exists(),
        "git should have stopped at a commit"
    );
}

#[test]
fn an_unknown_base_is_refused_before_anything_moves() {
    let (ctx, oids) = four_commit_ctx();
    let head_before = head_of_main(&ctx);

    let err = ctx
        .start_interactive_rebase(
            Some(git2::Oid::ZERO_SHA1.into()),
            &[todo(oids[1], RebaseAction::Pick, None)],
        )
        .expect_err("an unknown base must not read as a completed rebase");

    assert_eq!(err.code, Code::GitNotFound);
    assert_nothing_moved(&ctx, head_before);
}

#[test]
fn a_start_after_a_commit_landed_since_the_listing_is_refused() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit("A")
        .with_file("b.txt", "b")
        .with_commit("B")
        .build();
    without_commit_signing(&ctx);
    let base = oid_of(&ctx, "A").to_string();
    let listing = ctx.get_rebase_todo(&base, false).unwrap();
    commit_from_elsewhere(&ctx, "D");
    let head_before = head_of_main(&ctx);

    let err = ctx
        .start_rebase_from_preview(
            &listing,
            &[todo(oid_of(&ctx, "B"), RebaseAction::Pick, None)],
        )
        .expect_err("a todo that no longer lists the branch must not drop D");

    assert_eq!(err.code, Code::RebaseTodoStale);
    assert_eq!(
        err.message,
        "The branch changed after the rebase editor opened. Open it again to see the current commits."
    );
    assert_nothing_moved(&ctx, head_before);
}

#[test]
fn a_start_says_why_its_branch_cannot_be_read() {
    let (ctx, oids) = make_three_commit_ctx();
    let listing = ctx.get_rebase_todo(&oids[0].to_string(), false).unwrap();
    std::fs::write(ctx.repo_path().join(".git/refs/heads/main"), "damaged\n").unwrap();

    let err = ctx.start_rebase_from_preview(&listing, &[]).unwrap_err();

    assert_eq!(err.code, Code::GitError, "{}", err.message);
}

#[test]
fn a_start_whose_branch_was_deleted_is_refused_as_changed() {
    let (ctx, oids) = make_three_commit_ctx();
    let listing = ctx.get_rebase_todo(&oids[0].to_string(), false).unwrap();
    std::fs::remove_file(ctx.repo_path().join(".git/refs/heads/main")).unwrap();

    let err = ctx.start_rebase_from_preview(&listing, &[]).unwrap_err();

    assert_eq!(err.code, Code::RebaseTodoStale, "{}", err.message);
}

#[test]
fn a_start_listing_a_commit_twice_is_refused() {
    let (ctx, oids) = make_three_commit_ctx();
    without_commit_signing(&ctx);
    let head_before = head_of_main(&ctx);

    let err = ctx
        .start_interactive_rebase(
            Some(oids[0].into()),
            &[
                todo(oids[1], RebaseAction::Pick, None),
                todo(oids[1], RebaseAction::Pick, None),
                todo(oids[2], RebaseAction::Pick, None),
            ],
        )
        .expect_err("a commit listed twice is not the range");

    assert_eq!(err.code, Code::RebaseTodoStale);
    assert_nothing_moved(&ctx, head_before);
}

#[test]
fn a_start_listing_a_commit_outside_the_range_is_refused() {
    let (ctx, oids) = make_three_commit_ctx();
    without_commit_signing(&ctx);
    let head_before = head_of_main(&ctx);

    let err = ctx
        .start_interactive_rebase(
            Some(oids[1].into()),
            &[todo(oids[1], RebaseAction::Pick, None)],
        )
        .expect_err("the base itself is not in the range, though the count matches");

    assert_eq!(err.code, Code::RebaseTodoStale);
    assert_nothing_moved(&ctx, head_before);
}

#[test]
fn a_start_git_refuses_is_an_error_that_leaves_no_rebase() {
    let (ctx, oids) = make_three_commit_ctx();
    without_commit_signing(&ctx);
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("rebase.autostash", false)
        .unwrap();
    std::fs::write(ctx.repo().workdir().unwrap().join("file.txt"), "dirty").unwrap();
    let head_before = head_of_main(&ctx);

    let err = ctx
        .start_interactive_rebase(
            Some(oids[0].into()),
            &[
                todo(oids[1], RebaseAction::Pick, None),
                todo(oids[2], RebaseAction::Pick, None),
            ],
        )
        .expect_err("git refuses to rebase a dirty tree without autostash");

    assert_eq!(err.code, Code::RebaseError);
    assert_nothing_moved(&ctx, head_before);
}

#[test]
fn a_todo_git_refuses_to_run_leaves_the_branch_checked_out_and_no_rebase() {
    let (ctx, oids) = make_three_commit_ctx();
    without_commit_signing(&ctx);
    let head_before = head_of_main(&ctx);

    let err = ctx
        .start_interactive_rebase(
            Some(oids[0].into()),
            &[
                todo(oids[1], RebaseAction::Squash, None),
                todo(oids[2], RebaseAction::Pick, None),
            ],
        )
        .expect_err("git cannot squash the first commit of a todo into nothing");

    assert_eq!(err.code, Code::RebaseError);
    assert_nothing_moved(&ctx, head_before);
}
