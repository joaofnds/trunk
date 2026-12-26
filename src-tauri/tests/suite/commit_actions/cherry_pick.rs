use trunk_git::error::Code;

use crate::common::context::TestContext;

#[cfg(unix)]
#[test]
fn cherry_pick_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("side")
        .checkout("side")
        .with_file("side.txt", "side")
        .with_commit("Side work")
        .checkout("main")
        .build();
    let side = ctx.resolve_ref("side").unwrap();
    let left_running = ctx.install_hook_leaving_a_process_running("post-commit");

    let result = ctx.cherry_pick(&side);

    left_running.release();
    result.unwrap();
    assert!(ctx.repo_path().join("side.txt").exists());
}

#[test]
fn cherry_pick_of_a_change_head_already_has_ends_the_pick_and_says_so() {
    let ctx = TestContext::builder()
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
    let head_before = ctx.resolve_ref("HEAD").unwrap();

    let err = ctx.cherry_pick(&side_oid).unwrap_err();

    assert_eq!(err.code, Code::CherryPickEmpty);
    assert_eq!(ctx.repo().state(), git2::RepositoryState::Clean);
    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), head_before);
}

#[test]
fn cherry_pick_refused_by_a_conflicted_merge_says_why_and_leaves_the_merge() {
    let ctx = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_branch("side")
        .checkout("side")
        .with_file("f.txt", "side\n")
        .with_commit("Side change")
        .with_file("g.txt", "g\n")
        .with_commit("Add g")
        .checkout("main")
        .with_file("f.txt", "main\n")
        .with_commit("Main change")
        .with_conflict("side")
        .build();
    let add_g = ctx.resolve_ref("side").unwrap();

    let err = ctx.cherry_pick(&add_g).unwrap_err();

    assert_eq!(err.code, Code::ConflictInProgress);
    assert_eq!(ctx.repo().state(), git2::RepositoryState::Merge);
}
