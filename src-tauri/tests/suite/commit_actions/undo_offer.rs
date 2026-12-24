use trunk_git::error::Code;
use trunk_git::test_repo::RemoteCommit;
use trunk_lib::remote::PullStrategy;

use crate::commit_actions::fixtures::history::build_two_commit_ctx;
use crate::commit_actions::fixtures::terminal::terminal_git;
use crate::common::context::TestContext;

// --- what Undo takes back ---

fn on_main_beside_a_feature_branch() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature change")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("main.txt", "main change")
        .with_commit("Main commit")
        .build()
}

#[test]
fn undo_is_not_offered_once_a_checkout_moved_head() {
    let ctx = on_main_beside_a_feature_branch();

    ctx.checkout_branch("feature").unwrap();

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_after_a_checkout_takes_nothing_back() {
    let ctx = on_main_beside_a_feature_branch();
    ctx.checkout_branch("feature").unwrap();
    let feature_tip = ctx.resolve_ref("HEAD").unwrap();

    let err = ctx.undo_commit().unwrap_err();

    assert_eq!(err.code, Code::NothingToUndo);
    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), feature_tip);
}

#[test]
fn undo_is_not_offered_for_a_tip_a_checkout_put_there_once_the_commit_after_it_is_undone() {
    let ctx = on_main_beside_a_feature_branch();
    ctx.checkout_branch("feature").unwrap();
    std::fs::write(ctx.repo_path().join("more.txt"), "more").unwrap();
    ctx.stage_file("more.txt").unwrap();
    ctx.create_commit("More on feature", None).unwrap();

    ctx.undo_commit().unwrap();

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_is_not_offered_once_an_amend_rewrote_head() {
    let (ctx, _, _) = build_two_commit_ctx();

    ctx.amend_commit("Second commit, reworded", None).unwrap();

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_stays_offered_for_the_commit_beneath_an_undone_one() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("second.txt", "world")
        .with_commit("Second commit")
        .with_file("third.txt", "again")
        .with_commit("Third commit")
        .build();

    ctx.undo_commit().unwrap();

    assert!(ctx.check_undo_available().unwrap());
}

#[test]
fn undo_is_not_offered_once_a_pull_moved_head() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_tracking("origin", "main")
        .with_remote_commit(RemoteCommit {
            remote: "origin".into(),
            branch: "main".into(),
            path: "upstream.txt".into(),
            content: "theirs".into(),
            message: "Remote commit".into(),
        })
        .build();

    ctx.remote().pull(Some(PullStrategy::FfOnly)).unwrap();

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_is_not_offered_once_a_cherry_pick_moved_head() {
    let ctx = on_main_beside_a_feature_branch();
    let feature_tip = ctx.resolve_ref("feature").unwrap();

    ctx.cherry_pick(&feature_tip).unwrap();

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_is_not_offered_once_a_rebase_moved_head() {
    let ctx = on_main_beside_a_feature_branch();

    ctx.rebase_branch("feature").unwrap();

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_stays_offered_once_the_checked_out_branch_is_renamed() {
    let (ctx, _, _) = build_two_commit_ctx();

    ctx.rename_branch("main", "trunk").unwrap();

    assert!(ctx.check_undo_available().unwrap());
}

#[test]
fn undo_is_not_offered_in_a_repository_that_keeps_no_reflog() {
    let (ctx, _, _) = build_two_commit_ctx();
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("core.logAllRefUpdates", false)
        .unwrap();
    std::fs::remove_dir_all(ctx.repo_path().join(".git/logs")).unwrap();
    std::fs::write(ctx.repo_path().join("third.txt"), "third").unwrap();
    ctx.stage_file("third.txt").unwrap();

    ctx.create_commit("Third commit", None).unwrap();

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_stays_offered_once_a_terminal_reset_left_head_where_it_was() {
    let (ctx, _, _) = build_two_commit_ctx();
    std::fs::write(ctx.repo_path().join("second.txt"), "edited").unwrap();
    terminal_git(&ctx, &["add".as_ref(), "second.txt".as_ref()]);

    terminal_git(&ctx, &["reset".as_ref(), "-q".as_ref()]);

    assert!(ctx.check_undo_available().unwrap());
}

#[test]
fn undo_is_not_offered_once_a_terminal_reset_moved_head() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_file("second.txt", "world")
        .with_commit("Second commit")
        .with_file("third.txt", "again")
        .with_commit("Third commit")
        .build();

    terminal_git(
        &ctx,
        &[
            "reset".as_ref(),
            "-q".as_ref(),
            "--hard".as_ref(),
            "HEAD~1".as_ref(),
        ],
    );

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_stays_offered_once_the_checked_out_branch_is_renamed_in_a_terminal() {
    let (ctx, _, _) = build_two_commit_ctx();

    terminal_git(&ctx, &["branch".as_ref(), "-m".as_ref(), "trunk".as_ref()]);

    assert!(ctx.check_undo_available().unwrap());
}

#[test]
fn undo_is_not_offered_once_a_new_branch_was_checked_out_at_head() {
    let (ctx, _, _) = build_two_commit_ctx();

    terminal_git(
        &ctx,
        &[
            "checkout".as_ref(),
            "-q".as_ref(),
            "-b".as_ref(),
            "feature".as_ref(),
        ],
    );

    assert!(!ctx.check_undo_available().unwrap());
}

#[test]
fn undo_reports_a_head_log_it_cannot_read_rather_than_nothing_to_undo() {
    let (ctx, _, second_oid) = build_two_commit_ctx();
    let head_log = ctx.repo().path().join("logs/HEAD");
    std::fs::remove_file(&head_log).unwrap();
    std::fs::create_dir(&head_log).unwrap();

    let err = ctx.undo_commit().unwrap_err();

    assert_eq!(err.code, Code::GitError);
    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), second_oid);
}

#[test]
fn undo_is_offered_again_once_a_redo_restored_the_commit() {
    let (ctx, _, _) = build_two_commit_ctx();
    let undo = ctx.undo_commit().unwrap();

    ctx.redo_commit(undo).unwrap();

    assert!(ctx.check_undo_available().unwrap());
}
