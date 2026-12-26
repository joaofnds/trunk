use trunk_git::error::Code;
use trunk_lib::operation::Conclusion;
use trunk_lib::operation::in_progress::OperationType;

use crate::commit_actions::fixtures::history::on_a_branch_with_no_commit;
use crate::common::context::TestContext;

fn conflicting_cherry_pick_ctx() -> (TestContext, String) {
    let ctx = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_branch("side")
        .checkout("side")
        .with_file("f.txt", "side\n")
        .with_commit("Side change")
        .checkout("main")
        .with_file("f.txt", "main\n")
        .with_commit("Main change")
        .build();

    let side_oid = {
        let repo = ctx.repo();
        repo.revparse_single("side").unwrap().id().to_string()
    };
    (ctx, side_oid)
}

fn cherry_pick_head_exists(ctx: &TestContext) -> bool {
    ctx.repo_path()
        .join(".git")
        .join("CHERRY_PICK_HEAD")
        .exists()
}

fn resolve_conflict(ctx: &TestContext) {
    std::fs::write(ctx.repo_path().join("f.txt"), "resolved\n").unwrap();
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("f.txt")).unwrap();
    index.write().unwrap();
}

#[test]
fn committing_through_the_normal_form_concludes_the_cherry_pick() {
    let (ctx, side_oid) = conflicting_cherry_pick_ctx();
    let err = ctx.cherry_pick(&side_oid).unwrap_err();
    assert_eq!(err.code, Code::ConflictState);
    assert!(cherry_pick_head_exists(&ctx), "precondition");
    resolve_conflict(&ctx);

    ctx.create_commit("Resolved the pick", None).unwrap();

    assert!(
        !cherry_pick_head_exists(&ctx),
        "the commit must clear CHERRY_PICK_HEAD, not strand the repository"
    );
    let info = ctx.get_operation_state();
    assert!(matches!(info.op_type, OperationType::None));
}

#[test]
fn a_stopped_cherry_pick_names_the_commit_it_applies() {
    let (ctx, side_oid) = conflicting_cherry_pick_ctx();
    ctx.cherry_pick(&side_oid).unwrap_err();

    let info = ctx.get_operation_state();

    let commit = info.commit.expect("a cherry-pick names its commit");
    assert_eq!(commit.oid.to_string(), side_oid);
    assert_eq!(commit.summary, "Side change");
}

#[test]
fn cherry_pick_continue_commits_the_resolution_and_clears_the_state() {
    let (ctx, side_oid) = conflicting_cherry_pick_ctx();
    ctx.cherry_pick(&side_oid).unwrap_err();
    resolve_conflict(&ctx);

    let conclusion = ctx.cherry_pick_continue("Pick the side change").unwrap();

    assert_eq!(conclusion, Conclusion::Committed);
    assert!(!cherry_pick_head_exists(&ctx));
    let head = ctx.get_head_commit_message().unwrap();
    assert_eq!(head.message, "Pick the side change\n");
}

#[test]
fn cherry_pick_continue_ends_a_pick_resolved_back_to_head_without_a_commit() {
    let (ctx, side_oid) = conflicting_cherry_pick_ctx();
    ctx.cherry_pick(&side_oid).unwrap_err();
    let head_before = ctx.resolve_ref("HEAD").unwrap();
    std::fs::write(ctx.repo_path().join("f.txt"), "main\n").unwrap();
    ctx.mark_resolved("f.txt").unwrap();
    std::fs::write(ctx.repo_path().join("notes.txt"), "kept\n").unwrap();

    let conclusion = ctx.cherry_pick_continue_unasked().unwrap();

    assert_eq!(conclusion, Conclusion::Skipped);
    assert!(!cherry_pick_head_exists(&ctx));
    assert_eq!(ctx.resolve_ref("HEAD").unwrap(), head_before);
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("notes.txt")).unwrap(),
        "kept\n"
    );
}

fn stopped_two_commit_pick_ctx() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_branch("side")
        .checkout("side")
        .with_file("f.txt", "side\n")
        .with_commit("Side change")
        .with_file("g.txt", "extra\n")
        .with_commit("Side extra")
        .checkout("main")
        .with_file("f.txt", "main\n")
        .with_commit("Main change")
        .build();
    let pick = std::process::Command::new("git")
        .args(["cherry-pick", "main..side"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(
        !pick.status.success(),
        "the first pick must stop on its conflict"
    );
    assert_eq!(
        ctx.repo().state(),
        git2::RepositoryState::CherryPickSequence
    );
    ctx
}

fn summaries_from_head(ctx: &TestContext, count: usize) -> Vec<String> {
    let repo = ctx.repo();
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();
    walk.take(count)
        .map(|oid| {
            let commit = repo.find_commit(oid.unwrap()).unwrap();
            commit.summary().unwrap().unwrap().to_owned()
        })
        .collect()
}

#[test]
fn cherry_pick_continue_commits_the_resolution_and_applies_the_rest_of_the_sequence() {
    let ctx = stopped_two_commit_pick_ctx();
    resolve_conflict(&ctx);

    let conclusion = ctx.cherry_pick_continue("Pick the side change").unwrap();

    assert_eq!(conclusion, Conclusion::Committed);
    assert_eq!(ctx.repo().state(), git2::RepositoryState::Clean);
    assert_eq!(
        summaries_from_head(&ctx, 3),
        ["Side extra", "Pick the side change", "Main change"]
    );
}

#[test]
fn cherry_pick_continue_skips_a_resolution_back_to_head_and_applies_the_rest_of_the_sequence() {
    let ctx = stopped_two_commit_pick_ctx();
    std::fs::write(ctx.repo_path().join("f.txt"), "main\n").unwrap();
    ctx.mark_resolved("f.txt").unwrap();

    let conclusion = ctx.cherry_pick_continue_unasked().unwrap();

    assert_eq!(conclusion, Conclusion::Skipped);
    assert_eq!(ctx.repo().state(), git2::RepositoryState::Clean);
    assert_eq!(summaries_from_head(&ctx, 2), ["Side extra", "Main change"]);
}

#[test]
fn cherry_pick_continue_stops_on_the_next_commit_of_the_sequence_that_conflicts() {
    let ctx = TestContext::builder()
        .with_file("f.txt", "base\n")
        .with_commit("Base")
        .with_branch("side")
        .checkout("side")
        .with_file("f.txt", "side\n")
        .with_commit("Side change")
        .with_file("f.txt", "side again\n")
        .with_commit("Side change again")
        .checkout("main")
        .with_file("f.txt", "main\n")
        .with_commit("Main change")
        .build();
    let pick = std::process::Command::new("git")
        .args(["cherry-pick", "main..side"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(
        !pick.status.success(),
        "the first pick must stop on its conflict"
    );
    resolve_conflict(&ctx);

    let err = ctx
        .cherry_pick_continue("Pick the side change")
        .unwrap_err();

    assert_eq!(err.code, Code::ConflictState);
    assert_eq!(summaries_from_head(&ctx, 1), ["Pick the side change"]);
    let stopped_on = ctx.get_operation_state().commit.unwrap();
    assert_eq!(stopped_on.summary, "Side change again");
}

#[test]
fn cherry_pick_continue_asks_for_a_message_before_committing_a_resolution() {
    let (ctx, side_oid) = conflicting_cherry_pick_ctx();
    ctx.cherry_pick(&side_oid).unwrap_err();
    resolve_conflict(&ctx);

    let conclusion = ctx.cherry_pick_continue_unasked().unwrap();

    assert_eq!(conclusion, Conclusion::NeedsMessage);
    assert!(
        cherry_pick_head_exists(&ctx),
        "the pick waits for its message"
    );
}

#[cfg(unix)]
#[test]
fn cherry_pick_continue_refused_by_a_silent_hook_still_explains_the_refusal() {
    let (ctx, side_oid) = conflicting_cherry_pick_ctx();
    ctx.cherry_pick(&side_oid).unwrap_err();
    resolve_conflict(&ctx);
    ctx.install_hook("pre-commit", "exit 1");

    let err = ctx
        .cherry_pick_continue("Pick the side change")
        .unwrap_err();

    assert_eq!(
        err.message,
        "git exited with code 1 and printed no reason. A hook may have refused it."
    );
}

#[test]
fn cherry_pick_abort_restores_a_clean_tree() {
    let (ctx, side_oid) = conflicting_cherry_pick_ctx();
    ctx.cherry_pick(&side_oid).unwrap_err();
    assert!(cherry_pick_head_exists(&ctx), "precondition");

    ctx.cherry_pick_abort().unwrap();

    assert!(!cherry_pick_head_exists(&ctx));
    let info = ctx.get_operation_state();
    assert!(matches!(info.op_type, OperationType::None));
    assert_eq!(
        std::fs::read_to_string(ctx.repo_path().join("f.txt")).unwrap(),
        "main\n",
        "abort must restore HEAD's content"
    );
}

mod on_a_branch_with_no_commit {
    use super::*;

    #[test]
    fn continuing_a_pick_commits_the_resolution_as_the_first_commit() {
        let (ctx, side_oid) = on_a_branch_with_no_commit();
        ctx.cherry_pick(&side_oid).unwrap_err();
        resolve_conflict(&ctx);

        let conclusion = ctx.cherry_pick_continue("Pick the side change").unwrap();

        assert_eq!(conclusion, Conclusion::Committed);
        assert_eq!(summaries_from_head(&ctx, 2), ["Pick the side change"]);
    }

    #[test]
    fn continuing_a_pick_resolved_to_no_file_ends_it_without_a_commit() {
        let (ctx, side_oid) = on_a_branch_with_no_commit();
        ctx.cherry_pick(&side_oid).unwrap_err();
        std::fs::remove_file(ctx.repo_path().join("f.txt")).unwrap();
        ctx.mark_resolved("f.txt").unwrap();

        let conclusion = ctx.cherry_pick_continue_unasked().unwrap();

        assert_eq!(conclusion, Conclusion::Skipped);
        assert!(!cherry_pick_head_exists(&ctx));
    }
}

mod when_the_pick_was_ended_elsewhere {
    use super::*;

    fn with_a_file_staged_after_the_pick() -> TestContext {
        let (ctx, side_oid) = conflicting_cherry_pick_ctx();
        ctx.cherry_pick(&side_oid).unwrap_err();
        ctx.cherry_pick_abort().unwrap();
        resolve_conflict(&ctx);

        ctx
    }

    #[test]
    fn continuing_it_commits_none_of_what_is_staged() {
        let ctx = with_a_file_staged_after_the_pick();

        let refused = ctx
            .cherry_pick_continue("Pick the side change")
            .unwrap_err();

        assert_eq!(refused.code, Code::CherryPickError);
        assert_eq!(
            refused.message,
            "The cherry-pick has already ended, so nothing was committed."
        );
        assert_eq!(summaries_from_head(&ctx, 1), ["Main change"]);
    }

    #[test]
    fn continuing_it_asks_for_no_message() {
        let ctx = with_a_file_staged_after_the_pick();

        let refused = ctx.cherry_pick_continue_unasked().unwrap_err();

        assert_eq!(refused.code, Code::CherryPickError);
    }
}

mod when_another_writer_runs_meanwhile {
    use super::*;

    #[test]
    fn cherry_pick_continue_commits_the_file_the_other_writer_staged_first() {
        let (mut ctx, side_oid) = conflicting_cherry_pick_ctx();
        ctx.cherry_pick(&side_oid).unwrap_err();
        resolve_conflict(&ctx);

        ctx.act_while_another_writer_stages("a.txt", |ctx| {
            ctx.cherry_pick_continue("Pick the side change").map(drop)
        })
        .expect("cherry_pick_continue failed");

        ctx.assert_head_has_file("a.txt");
        assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
    }

    #[test]
    fn cherry_pick_abort_leaves_no_conflict_behind() {
        let (mut ctx, side_oid) = conflicting_cherry_pick_ctx();
        ctx.cherry_pick(&side_oid).unwrap_err();

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.cherry_pick_abort().map(drop))
            .expect("cherry_pick_abort failed");

        assert!(!ctx.repo().index().unwrap().has_conflicts());
    }
}
