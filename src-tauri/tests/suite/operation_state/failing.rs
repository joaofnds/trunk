use trunk_git::error::Code;
use trunk_lib::operation::merge::MergeBeginResult;

use crate::common::context::TestContext;
use crate::operation_state::fixtures::diverged::diverged_on_one_file;

const BLOCKED: &str = "src/conflict.rs";

fn set_config(ctx: &TestContext, name: &str, value: &str) {
    let mut config = ctx.repo().config().unwrap();
    config.set_str(name, value).unwrap();
}

fn write_file(ctx: &TestContext, file: &str, content: &str) {
    let path = ctx.repo_path().join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

/// `main` adds a file that `feature` has only as an untracked file, so git refuses to
/// write over it. `feature` is checked out.
fn an_untracked_file_in_the_way() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file(BLOCKED, "theirs")
        .with_commit("Main commit")
        .checkout("feature")
        .with_file("feature.txt", "feature")
        .with_commit("Feature commit")
        .build();
    write_file(&ctx, BLOCKED, "mine");
    ctx
}

/// Two commits on `feature` that each conflict with `main`, checked out on `feature`.
fn two_conflicting_commits() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "first")
        .with_commit("First")
        .with_file("file.txt", "second")
        .with_commit("Second")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .build()
}

fn stopped_commit(ctx: &TestContext) -> Option<String> {
    let repo = ctx.repo();
    let stopped = repo.revparse_single("REBASE_HEAD").ok()?;
    let commit = stopped.peel_to_commit().ok()?;
    commit.summary().ok().flatten().map(str::to_owned)
}

#[test]
fn reports_a_refused_merge_over_an_untracked_file_named_conflict() {
    let ctx = an_untracked_file_in_the_way();

    let err = ctx.merge_branch_begin("main").unwrap_err();

    assert_eq!(err.code, Code::MergeError);
    assert!(err.message.contains(BLOCKED), "{}", err.message);
}

#[test]
fn reports_a_second_merge_refused_while_one_is_stopped_on_a_conflict() {
    let ctx = diverged_on_one_file();
    ctx.merge_branch_begin("main").unwrap();

    let err = ctx.merge_branch_begin("main").unwrap_err();

    assert_eq!(err.code, Code::MergeError);
}

#[test]
fn hands_over_a_merge_whose_conflicts_git_resolved_from_memory() {
    let ctx = diverged_on_one_file();
    set_config(&ctx, "rerere.enabled", "true");
    set_config(&ctx, "rerere.autoupdate", "true");
    ctx.merge_branch_begin("main").unwrap();
    write_file(&ctx, "file.txt", "resolved");
    ctx.mark_resolved("file.txt").unwrap();
    ctx.merge_continue("Merge main").unwrap();
    let repo = ctx.repo();
    let before_merge = repo.revparse_single("HEAD~1").unwrap();
    repo.reset(&before_merge, git2::ResetType::Hard, None)
        .unwrap();

    let result = ctx.merge_branch_begin("main").unwrap();

    assert!(matches!(result, MergeBeginResult::Conflicts));
}

#[test]
fn reports_a_refused_rebase_over_an_untracked_file_named_conflict() {
    let ctx = an_untracked_file_in_the_way();

    let err = ctx.rebase_branch("main").unwrap_err();

    assert_eq!(err.code, Code::RebaseError);
    assert!(err.message.contains(BLOCKED), "{}", err.message);
}

#[test]
fn stops_a_rebase_on_a_conflict_when_git_gives_no_conflict_advice() {
    let ctx = diverged_on_one_file();
    set_config(&ctx, "advice.mergeConflict", "false");

    ctx.rebase_branch("main").unwrap();

    assert_eq!(stopped_commit(&ctx).as_deref(), Some("Feature commit"));
}

#[test]
fn stops_a_rebase_on_a_conflict_under_the_apply_backend() {
    let ctx = diverged_on_one_file();
    set_config(&ctx, "rebase.backend", "apply");

    ctx.rebase_branch("main").unwrap();

    assert_eq!(stopped_commit(&ctx).as_deref(), Some("Feature commit"));
}

#[test]
fn stops_a_skip_on_the_next_conflict() {
    let ctx = two_conflicting_commits();
    ctx.rebase_branch("main").unwrap();

    ctx.rebase_skip().unwrap();

    assert_eq!(stopped_commit(&ctx).as_deref(), Some("Second"));
}

#[test]
fn reports_a_skip_git_could_not_carry_out() {
    let ctx = two_conflicting_commits();
    ctx.rebase_branch("main").unwrap();
    std::fs::write(ctx.repo().path().join("index.lock"), "").unwrap();

    let err = ctx.rebase_skip().unwrap_err();

    assert_eq!(err.code, Code::RebaseError);
}

#[test]
fn stops_a_continue_on_the_next_conflict() {
    let ctx = two_conflicting_commits();
    ctx.rebase_branch("main").unwrap();
    write_file(&ctx, "file.txt", "resolved");
    ctx.mark_resolved("file.txt").unwrap();

    ctx.rebase_continue(None).unwrap();

    assert_eq!(stopped_commit(&ctx).as_deref(), Some("Second"));
}

#[test]
fn refuses_to_continue_a_rebase_with_conflicts_left() {
    let ctx = two_conflicting_commits();
    ctx.rebase_branch("main").unwrap();

    let err = ctx.rebase_continue(None).unwrap_err();

    assert_eq!(err.code, Code::UnresolvedConflicts);
}

#[test]
fn reports_a_commit_that_cannot_be_applied_over_an_untracked_file() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .with_file(BLOCKED, "theirs")
        .with_commit("Adds the file")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .build();
    ctx.rebase_branch("main").unwrap();
    write_file(&ctx, "file.txt", "resolved");
    ctx.mark_resolved("file.txt").unwrap();
    write_file(&ctx, BLOCKED, "mine");

    let err = ctx.rebase_continue(None).unwrap_err();

    assert_eq!(err.code, Code::RebaseError);
    assert!(err.message.contains(BLOCKED), "{}", err.message);
}
