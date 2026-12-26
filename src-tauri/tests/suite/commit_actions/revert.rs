use trunk_git::error::Code;
use trunk_lib::operation::Conclusion;

use crate::commit_actions::fixtures::history::{build_two_commit_ctx, on_a_branch_with_no_commit};
use crate::common::context::TestContext;

#[test]
fn revert_refused_by_a_conflicted_merge_says_why_and_leaves_the_merge() {
    let ctx = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_file("g.txt", "g\n")
        .with_commit("Add g")
        .with_branch("side")
        .checkout("side")
        .with_file("f.txt", "side\n")
        .with_commit("Side change")
        .checkout("main")
        .with_file("f.txt", "main\n")
        .with_commit("Main change")
        .with_conflict("side")
        .build();
    let add_g = ctx.resolve_ref("HEAD~1").unwrap();

    let err = ctx.revert_commit_begin(&add_g).unwrap_err();

    assert_eq!(err.code, Code::ConflictInProgress);
    assert_eq!(ctx.repo().state(), git2::RepositoryState::Merge);
}

#[test]
fn revert_commit_begin_stages_removal_and_carries_default_message() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();

    let result = ctx.revert_commit_begin(&second_oid);
    let begin = result.expect("clean revert begin should succeed");

    let message = begin.expect("clean revert carries a message");
    assert!(
        message.starts_with("Revert \"Second commit\""),
        "got: {message:?}"
    );
    assert!(
        message.contains(&format!("This reverts commit {second_oid}.")),
        "message must carry the full 40-char OID; got: {message:?}"
    );
    assert!(
        ctx.repo_path().join(".git").join("REVERT_HEAD").exists(),
        "begin sets REVERT_HEAD (not committed yet)"
    );
    assert!(
        !ctx.repo_path().join("second.txt").exists(),
        "second.txt should be removed by the staged revert"
    );
}

#[test]
fn a_stopped_revert_names_the_commit_it_undoes() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();
    ctx.revert_commit_begin(&second_oid).unwrap();

    let info = ctx.get_operation_state();

    let commit = info.commit.expect("a revert names its commit");
    assert_eq!(commit.oid.to_string(), second_oid);
    assert_eq!(commit.summary, "Second commit");
}

#[test]
fn revert_commit_begin_refuses_while_changes_are_staged() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();
    std::fs::write(ctx.repo_path().join("file.txt"), "staged edit").unwrap();
    ctx.stage_file("file.txt").unwrap();

    let refusal = ctx
        .revert_commit_begin(&second_oid)
        .expect_err("a revert would take the staged edit into its commit");

    assert_eq!(refusal.code, Code::StagedChanges);
    assert!(
        !ctx.repo_path().join(".git").join("REVERT_HEAD").exists(),
        "no revert was started"
    );
    assert_eq!(ctx.staged_content("file.txt"), "staged edit");
}

#[test]
fn revert_commit_begin_refuses_what_is_staged_on_a_branch_with_no_commit() {
    let (ctx, side_oid) = on_a_branch_with_no_commit();
    std::fs::write(ctx.repo_path().join("new.txt"), "staged").unwrap();
    ctx.stage_file("new.txt").unwrap();

    let refusal = ctx.revert_commit_begin(&side_oid).unwrap_err();

    assert_eq!(refusal.code, Code::StagedChanges);
}

#[test]
fn revert_commit_begin_stops_on_a_conflict_on_a_branch_with_no_commit() {
    let (ctx, side_oid) = on_a_branch_with_no_commit();

    let stopped = ctx.revert_commit_begin(&side_oid).unwrap_err();

    assert_eq!(stopped.code, Code::ConflictState);
}

#[test]
fn revert_continue_commits_and_clears_revert_head() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();
    ctx.revert_commit_begin(&second_oid)
        .expect("begin should succeed");

    let conclusion = ctx
        .revert_continue("Revert \"Second commit\"\n\nedited")
        .expect("continue should succeed");

    assert_eq!(conclusion, Conclusion::Committed);
    assert!(
        !ctx.repo_path().join(".git").join("REVERT_HEAD").exists(),
        "git commit -m clears REVERT_HEAD"
    );
    assert!(
        !ctx.repo_path().join("second.txt").exists(),
        "second.txt stays removed after the revert is committed"
    );
}

#[test]
fn revert_commit_begin_ends_a_revert_head_already_undoes() {
    let ctx = TestContext::builder()
        .with_file("f.txt", "a\n")
        .with_commit("Initial commit")
        .with_file("f.txt", "b\n")
        .with_commit("Change")
        .with_file("f.txt", "a\n")
        .with_commit("Undo the change by hand")
        .build();
    let change = ctx.resolve_ref("HEAD~1").unwrap();
    let head_before = ctx.resolve_ref("HEAD").unwrap();

    let err = ctx
        .revert_commit_begin(&change)
        .expect_err("a revert HEAD already undoes has nothing to commit");

    assert_eq!(err.code, Code::RevertEmpty);
    assert!(!ctx.repo_path().join(".git").join("REVERT_HEAD").exists());
    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), head_before);
}

#[test]
fn revert_continue_ends_a_revert_whose_changes_were_unstaged_without_a_commit() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();
    ctx.revert_commit_begin(&second_oid).unwrap();
    let head_before = ctx.resolve_ref("HEAD").unwrap();
    ctx.unstage_file("second.txt").unwrap();

    let conclusion = ctx.revert_continue_unasked().unwrap();

    assert_eq!(conclusion, Conclusion::Skipped);
    assert!(!ctx.repo_path().join(".git").join("REVERT_HEAD").exists());
    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), head_before);
}

#[test]
fn revert_continue_skips_a_resolution_back_to_head_and_reverts_the_rest_of_the_sequence() {
    let ctx = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_file("f.txt", "a\n")
        .with_commit("Change f")
        .with_file("g.txt", "g\n")
        .with_commit("Add g")
        .with_file("f.txt", "c\n")
        .with_commit("Change f again")
        .build();
    let revert = std::process::Command::new("git")
        .args([
            "-c",
            "core.editor=true",
            "revert",
            "--edit",
            "HEAD~2",
            "HEAD~1",
        ])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(
        !revert.status.success(),
        "the first revert must stop on its conflict"
    );
    assert_eq!(ctx.repo().state(), git2::RepositoryState::RevertSequence);
    ctx.repo()
        .config()
        .unwrap()
        .set_str("core.editor", "false")
        .unwrap();
    std::fs::write(ctx.repo_path().join("f.txt"), "c\n").unwrap();
    ctx.mark_resolved("f.txt").unwrap();

    let conclusion = ctx.revert_continue_unasked().unwrap();

    assert_eq!(conclusion, Conclusion::Skipped);
    assert_eq!(ctx.repo().state(), git2::RepositoryState::Clean);
    ctx.assert_head_message("Revert \"Add g\"");
    assert!(!ctx.repo_path().join("g.txt").exists());
}

#[test]
fn revert_abort_restores_the_reverted_file() {
    let (ctx, _first_oid, second_oid) = build_two_commit_ctx();
    ctx.revert_commit_begin(&second_oid)
        .expect("begin should succeed");

    ctx.revert_abort().expect("abort should succeed");

    assert!(
        !ctx.repo_path().join(".git").join("REVERT_HEAD").exists(),
        "revert --abort clears REVERT_HEAD"
    );
    assert!(
        ctx.repo_path().join("second.txt").exists(),
        "revert --abort restores the staged removal"
    );
}
