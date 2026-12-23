mod common;
#[path = "common/sources.rs"]
mod sources;

use std::path::Path;
use trunk_git::error::Code;

use common::context::TestContext;
use trunk_lib::commands::operation_state::OperationType;
use trunk_lib::commands::operation_state::{
    MergeBeginResult, merge_branch_begin_inner, rebase_branch_inner,
};

#[test]
fn clean_repo_returns_none_operation_type() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build();

    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::None));
    assert!(info.source_branch.is_none());
    assert!(info.target_branch.is_none());
    assert!(info.progress.is_none());
}

#[test]
fn merge_in_progress_reports_merge_state() {
    // Use with_conflict builder (which uses libgit2 merge) to create merge state,
    // then manually write MERGE_MSG for the operation_state parser to find.
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    // Write MERGE_MSG manually (libgit2 merge does not create it; git CLI does)
    let repo = ctx.repo();
    let git_dir = repo.path();
    std::fs::write(git_dir.join("MERGE_MSG"), "Merge branch 'feature'\n").unwrap();

    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::Merge));
    assert_eq!(info.source_branch, Some("feature".to_string()));
    assert_eq!(info.target_branch, Some("main".to_string()));
    assert!(info.progress.is_none());
}

fn merging_feature_with_a_conflict() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build()
}

#[test]
fn a_merge_whose_message_names_no_branch_names_the_branch_it_merges() {
    let ctx = merging_feature_with_a_conflict();
    std::fs::write(
        ctx.repo().path().join("MERGE_MSG"),
        "Bring in the feature work\n",
    )
    .unwrap();

    let info = ctx.get_operation_state().unwrap();

    assert_eq!(info.source_branch.as_deref(), Some("feature"));
}

#[test]
fn a_merge_of_a_commit_no_branch_points_at_names_no_source() {
    let ctx = merging_feature_with_a_conflict();
    let repo = ctx.repo();
    std::fs::write(repo.path().join("MERGE_MSG"), "Merge commit 'abc1234'\n").unwrap();
    repo.find_branch("feature", git2::BranchType::Local)
        .unwrap()
        .delete()
        .unwrap();

    let info = ctx.get_operation_state().unwrap();

    assert_eq!(info.source_branch, None);
}

#[test]
fn a_fetched_branch_keeps_its_name_in_the_merge_banner() {
    let ctx = merging_feature_with_a_conflict();
    std::fs::write(
        ctx.repo().path().join("MERGE_MSG"),
        "Merge branch 'topic' of https://example.invalid/remote into main\n",
    )
    .unwrap();

    assert_eq!(
        ctx.get_operation_state().unwrap().source_branch.as_deref(),
        Some("topic")
    );
}

#[test]
fn a_tag_merge_names_the_tag() {
    let ctx = merging_feature_with_a_conflict();
    std::fs::write(ctx.repo().path().join("MERGE_MSG"), "Merge tag 'v1'\n").unwrap();

    let info = ctx.get_operation_state().unwrap();

    assert_eq!(info.source_branch.as_deref(), Some("v1"));
}

#[test]
fn a_merge_of_a_tip_two_branches_share_names_no_source() {
    let ctx = merging_feature_with_a_conflict();
    let repo = ctx.repo();
    std::fs::write(repo.path().join("MERGE_MSG"), "Merge commit 'abc1234'\n").unwrap();
    let feature_tip = repo
        .find_branch("feature", git2::BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap();
    for name in ["release", "zz-release"] {
        repo.branch(name, &feature_tip, false).unwrap();
    }

    let info = ctx.get_operation_state().unwrap();

    assert_eq!(
        info.source_branch, None,
        "a banner must not guess which of the branches at the merged tip the user merged"
    );
}

#[test]
fn merge_branch_begin_non_conflicting_then_continue_creates_merge_commit() {
    // Divergent changes on DIFFERENT files -> non-ff clean merge. The two-step
    // flow stages on begin (Ready), then merge_continue finalizes the commit.
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .build();

    let result = ctx.merge_branch_begin("feature").unwrap();
    let message = match result {
        MergeBeginResult::Ready { message, .. } => message,
        other => panic!("expected Ready for a clean non-ff merge, got {other:?}"),
    };
    // Begin staged without committing: still mid-merge with MERGE_HEAD set.
    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::Merge));

    // Finalize with the default message.
    ctx.merge_continue(Some(&message)).unwrap();

    // After continue, repo is clean and HEAD is a 2-parent merge commit.
    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::None));
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2);
}

#[test]
fn merge_branch_begin_fast_forward_when_linear() {
    // Feature ahead, main not diverged -> fast-forward, no editor, 1-parent HEAD.
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .build();

    let result = ctx.merge_branch_begin("feature").unwrap();
    assert!(
        matches!(result, MergeBeginResult::FastForwarded),
        "expected FastForwarded, got {result:?}"
    );

    // Fast-forward merge: HEAD has 1 parent (not a merge commit).
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 1);
}

#[test]
fn merge_branch_begin_with_conflict_returns_conflicts() {
    // A conflicting non-ff merge returns the Conflicts variant (NOT an Err) and
    // leaves MERGE_HEAD set for the continue UI.
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .build();

    let result = ctx.merge_branch_begin("feature").unwrap();
    assert!(
        matches!(result, MergeBeginResult::Conflicts),
        "expected Conflicts, got {result:?}"
    );
    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::Merge));
}

#[test]
fn merge_abort_clears_merge_state() {
    // Use with_conflict builder to set up merge state reliably
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    // Repo is now in merge state (from with_conflict)
    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::Merge));

    // Abort the merge
    let result = ctx.merge_abort();
    assert!(result.is_ok(), "merge_abort should succeed: {result:?}");

    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::None));
}

#[test]
fn rebase_branch_with_no_conflicts_completes() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("main.txt", "main work")
        .with_commit("Main commit")
        .checkout("feature")
        .build();

    let result = ctx.rebase_branch("main");
    assert!(result.is_ok(), "rebase_branch should succeed: {result:?}");

    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::None));
}

#[test]
fn rebase_abort_clears_rebase_state() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .build();

    // Start conflicting rebase (will leave repo in rebase state)
    let _result = ctx.rebase_branch("main");

    // Abort it
    let result = ctx.rebase_abort();
    assert!(result.is_ok(), "rebase_abort should succeed: {result:?}");

    let info = ctx.get_operation_state().unwrap();
    assert!(matches!(info.op_type, OperationType::None));
}

#[test]
fn rebase_continue_after_resolving_conflict_completes() {
    // Regression: `git rebase --continue` opens the commit-message editor for the
    // re-applied commit. Without GIT_EDITOR pinned, the subprocess inherits an ambient
    // interactive editor (e.g. nvim) with no TTY and blocks forever, so the command
    // never returns and the UI freezes. This asserts the resolve-then-continue path
    // actually completes.
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .build();

    // The discriminator: without it, a reverted pin falls back to the host's editor and
    // this test's outcome is decided by whether that editor happens to fail on a null
    // stdin, not by the production code. `false` fails for the pinned reason.
    ctx.repo()
        .config()
        .unwrap()
        .set_str("core.editor", "false")
        .unwrap();

    // Conflicting rebase leaves the repo mid-rebase on the conflicted commit.
    let _ = ctx.rebase_branch("main");
    let info = ctx.get_operation_state().unwrap();
    assert!(
        matches!(info.op_type, OperationType::Rebase),
        "expected a paused rebase, got {:?}",
        info.op_type
    );

    // Resolve the conflict and stage it, as the merge editor's "Mark Resolved" does.
    std::fs::write(ctx.repo_path().join("file.txt"), "resolved content\n").unwrap();
    ctx.mark_resolved("file.txt").unwrap();

    // Must complete, not hang or error, and leave the repo out of the rebase.
    let result = ctx.rebase_continue(None);
    assert!(
        result.is_ok(),
        "rebase_continue should complete after resolution: {result:?}"
    );
    let info = ctx.get_operation_state().unwrap();
    assert!(
        matches!(info.op_type, OperationType::None),
        "rebase should be finished, got {:?}",
        info.op_type
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn rebase_skip_with_a_later_reword_completes() {
    // `git rebase --skip` resumes the todo list, so a reword/squash step after the
    // skipped commit opens the commit-message editor exactly as --continue does.
    // core.editor is pinned to a failing command so the skip fails unless the command
    // sets GIT_EDITOR itself. `just cargo-test` scrubs the ambient editor vars, without
    // which an exported GIT_EDITOR outranks core.editor and this passes vacuously.
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Conflicting commit")
        .with_file("other.txt", "other")
        .with_commit("Commit to reword")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .build();

    let repo = ctx.repo();
    repo.config()
        .unwrap()
        .set_str("core.editor", "false")
        .unwrap();

    // Turn the second todo line into a reword, so the rebase has an editor step waiting
    // beyond the commit that conflicts.
    let seq_editor = ctx.data_dir().join("seq-editor.sh");
    std::fs::write(
        &seq_editor,
        "#!/bin/sh\nawk 'NR==2 && /^pick/ { sub(/^pick/, \"reword\") } { print }' \"$1\" > \"$1.new\" && mv \"$1.new\" \"$1\"\n",
    )
    .unwrap();
    let _ = std::process::Command::new("git")
        .args(["rebase", "-i", "main"])
        .current_dir(ctx.repo_path())
        .env(
            "GIT_SEQUENCE_EDITOR",
            format!("sh {}", seq_editor.display()),
        )
        .env("GIT_EDITOR", "true")
        .output()
        .unwrap();

    let info = ctx.get_operation_state().unwrap();
    assert!(
        matches!(info.op_type, OperationType::Rebase),
        "expected a paused rebase, got {:?}",
        info.op_type
    );

    let result = ctx.rebase_skip();

    assert!(
        result.is_ok(),
        "rebase_skip should complete through the reword step: {result:?}"
    );
    let info = ctx.get_operation_state().unwrap();
    assert!(
        matches!(info.op_type, OperationType::None),
        "rebase should be finished, got {:?}",
        info.op_type
    );
}

/// git parses options before positionals, so an argument reaching an option slot
/// is read as an option and never as the ref the user picked. `git rebase` turns
/// that into arbitrary code execution through `--exec`, and `git merge` into a
/// silent switch of merge target. A repo-controlled ref name reaches both.
fn plant_ref(ctx: &TestContext, name: &str, target: &str) {
    let repo = ctx.repo();
    let oid = repo.revparse_single(target).unwrap().id();
    repo.reference(name, oid, true, "plant").unwrap();
}

#[test]
fn merge_resolves_an_option_shaped_branch_name_as_a_ref() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build();
    plant_ref(&ctx, "refs/heads/--no-ff", "HEAD");

    let result = merge_branch_begin_inner(ctx.path(), "--no-ff", ctx.state_map());

    assert!(
        matches!(result, Ok(MergeBeginResult::FastForwarded)),
        "the branch named --no-ff should merge as a ref, not be parsed as an option: {:?}",
        result.err()
    );
}

#[test]
fn rebase_resolves_an_option_shaped_branch_name_as_a_ref() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file("main.txt", "main")
        .with_commit("Main commit")
        .build();
    plant_ref(&ctx, "refs/heads/--exec=/bin/false", "feature");

    let result = rebase_branch_inner(ctx.path(), "--exec=/bin/false", ctx.state_map());

    assert!(
        result.is_ok(),
        "the branch named --exec=... should rebase as a ref, not run as a command: {:?}",
        result.err()
    );
}

/// A feature branch whose one commit conflicts with `main`, checked out on `feature`.
fn diverged_on_one_file() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .checkout("feature")
        .build()
}

#[test]
fn a_paused_rebase_names_the_branch_it_rebases_onto() {
    let ctx = diverged_on_one_file();

    let _ = ctx.rebase_branch("main");
    let info = ctx.get_operation_state().unwrap();

    assert_eq!(info.source_branch.as_deref(), Some("feature"));
    assert_eq!(info.target_branch.as_deref(), Some("main"));
}

#[test]
fn a_paused_rebase_onto_a_commit_no_branch_points_at_names_the_commit_not_a_branch() {
    let ctx = diverged_on_one_file();
    let onto = ctx.repo().revparse_single("main").unwrap().id();
    let _ = ctx.rebase_branch("main");
    let parent = ctx.repo().find_commit(onto).unwrap().parent_id(0).unwrap();
    ctx.repo()
        .reference(
            "refs/heads/main",
            parent,
            true,
            "move main off the onto commit",
        )
        .unwrap();

    let info = ctx.get_operation_state().unwrap();

    assert!(matches!(info.op_type, OperationType::Rebase));
    assert_eq!(info.target_branch, None);
    assert_eq!(info.onto_oid, Some(onto.to_string()));
}

#[test]
fn a_paused_rebase_onto_a_tip_two_branches_share_names_the_commit_not_a_guess() {
    let ctx = diverged_on_one_file();
    let repo = ctx.repo();
    let onto = repo
        .revparse_single("main")
        .unwrap()
        .peel_to_commit()
        .unwrap();
    repo.branch("hotfix", &onto, false).unwrap();
    let onto = onto.id();

    let _ = ctx.rebase_branch("main");
    let info = ctx.get_operation_state().unwrap();

    assert_eq!(info.target_branch, None);
    assert_eq!(info.onto_oid, Some(onto.to_string()));
}

mod a_failed_merge_or_rebase {
    use super::*;

    const BLOCKED: &str = "src/conflict.rs";

    fn set_config(ctx: &TestContext, name: &str, value: &str) {
        let mut config = ctx.repo().config().unwrap();
        config.set_str(name, value).unwrap();
    }

    fn write(ctx: &TestContext, file: &str, content: &str) {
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
        write(&ctx, BLOCKED, "mine");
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
        write(&ctx, "file.txt", "resolved");
        ctx.mark_resolved("file.txt").unwrap();
        ctx.merge_continue(Some("Merge main")).unwrap();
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
        write(&ctx, "file.txt", "resolved");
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
        write(&ctx, "file.txt", "resolved");
        ctx.mark_resolved("file.txt").unwrap();
        write(&ctx, BLOCKED, "mine");

        let err = ctx.rebase_continue(None).unwrap_err();

        assert_eq!(err.code, Code::RebaseError);
        assert!(err.message.contains(BLOCKED), "{}", err.message);
    }
}

/// Each merge and rebase step run while another writer holds the repository: that
/// writer read before the step started, and writes once the step waits for it.
mod when_another_writer_runs_meanwhile {
    use super::*;

    fn merge_stopped_on_a_conflict() -> TestContext {
        TestContext::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_branch("feature")
            .checkout("feature")
            .with_file("file.txt", "feature content")
            .with_commit("Feature commit")
            .checkout("main")
            .with_file("file.txt", "main content")
            .with_commit("Main commit")
            .with_conflict("feature")
            .build()
    }

    fn rebase_stopped_on_a_conflict() -> TestContext {
        let ctx = diverged_on_one_file();
        ctx.rebase_branch("main").expect("rebase_branch failed");
        assert!(
            has_conflicts(&ctx),
            "the rebase did not stop on its conflict"
        );

        ctx
    }

    fn resolve(ctx: &TestContext) {
        std::fs::write(ctx.repo_path().join("file.txt"), "resolved content\n").unwrap();
        ctx.mark_resolved("file.txt").unwrap();
    }

    fn has_conflicts(ctx: &TestContext) -> bool {
        ctx.repo().index().unwrap().has_conflicts()
    }

    #[test]
    fn merge_continue_commits_the_file_the_other_writer_staged_first() {
        let mut ctx = merge_stopped_on_a_conflict();
        resolve(&ctx);

        ctx.act_while_another_writer_stages("a.txt", |ctx| {
            ctx.merge_continue(Some("Merge feature")).map(drop)
        })
        .expect("merge_continue failed");

        ctx.assert_head_has_file("a.txt");
        assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
    }

    #[test]
    fn merge_abort_leaves_no_conflict_behind() {
        let mut ctx = merge_stopped_on_a_conflict();

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.merge_abort().map(drop))
            .expect("merge_abort failed");

        assert!(!has_conflicts(&ctx));
    }

    #[test]
    fn rebase_continue_commits_its_message_and_the_file_the_other_writer_staged_first() {
        let mut ctx = rebase_stopped_on_a_conflict();
        resolve(&ctx);

        ctx.act_while_another_writer_stages("a.txt", |ctx| {
            ctx.rebase_continue(Some("Resolved feature")).map(drop)
        })
        .expect("rebase_continue failed");

        ctx.assert_head_message("Resolved feature");
        ctx.assert_head_has_file("a.txt");
        assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
    }

    #[test]
    fn rebase_skip_leaves_no_conflict_behind() {
        let mut ctx = rebase_stopped_on_a_conflict();

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.rebase_skip().map(drop))
            .expect("rebase_skip failed");

        assert!(!has_conflicts(&ctx));
    }

    #[test]
    fn rebase_abort_leaves_no_conflict_behind() {
        let mut ctx = rebase_stopped_on_a_conflict();

        ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.rebase_abort().map(drop))
            .expect("rebase_abort failed");

        assert!(!has_conflicts(&ctx));
    }

    #[test]
    fn merge_branch_begin_fast_forward_leaves_only_the_other_writers_file_staged() {
        let mut ctx = TestContext::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_branch("feature")
            .checkout("feature")
            .with_file("feature.txt", "feature work")
            .with_commit("Feature commit")
            .checkout("main")
            .build();

        ctx.act_while_another_writer_stages("a.txt", |ctx| {
            ctx.merge_branch_begin("feature").map(drop)
        })
        .expect("merge_branch_begin failed");

        assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
    }

    #[test]
    fn rebase_branch_refuses_once_the_other_writer_staged_a_file() {
        let mut ctx = diverged_on_one_file();
        ctx.repo()
            .config()
            .unwrap()
            .set_bool("rebase.autoStash", false)
            .unwrap();
        let feature_before = ctx.resolve_ref("feature").unwrap();

        let err = ctx
            .act_while_another_writer_stages("a.txt", |ctx| ctx.rebase_branch("main").map(drop))
            .expect_err("rebase_branch ran over a staged file");

        assert_eq!(err.code, Code::RebaseError);
        assert_eq!(ctx.resolve_ref("feature").unwrap(), feature_before);
        assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
    }

    #[test]
    fn merge_branch_begin_refuses_a_merge_once_the_other_writer_staged_a_file() {
        let mut ctx = TestContext::builder()
            .with_file("file.txt", "hello")
            .with_commit("Initial commit")
            .with_branch("feature")
            .checkout("feature")
            .with_file("feature.txt", "feature work")
            .with_commit("Feature commit")
            .checkout("main")
            .with_file("main.txt", "main work")
            .with_commit("Main commit")
            .build();

        let err = ctx
            .act_while_another_writer_stages("a.txt", |ctx| {
                ctx.merge_branch_begin("feature").map(drop)
            })
            .expect_err("merge_branch_begin merged over a staged file");

        assert_eq!(err.code, Code::MergeError);
        assert!(!ctx.repo().path().join("MERGE_HEAD").exists());
        assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
    }
}

/// The lines before a source's tests that search a text for the words git reports a
/// conflict in.
fn searches_for_a_conflict_in_text(source: &str) -> Vec<&str> {
    let production = source.split("#[cfg(test)]").next().unwrap();
    production
        .lines()
        .filter(|line| {
            let line = line.to_lowercase();
            let searches = line.contains("contains(\"") || line.contains("includes(\"");
            searches
                && ["conflict", "could not apply", "automatic merge failed"]
                    .iter()
                    .any(|words| line.contains(words))
        })
        .collect()
}

#[test]
fn a_search_for_a_conflict_in_text_is_found() {
    let source = r#"
        let paused = stderr.to_lowercase().contains("conflict");
        let status = status.contains(Status::CONFLICTED);
        if (msg.includes("could not apply")) {
    "#;

    assert_eq!(searches_for_a_conflict_in_text(source).len(), 2);
}

#[test]
fn no_command_learns_of_a_conflict_from_gits_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = sources::rust_sources(&root.join("src/commands"));
    files.retain(|file| !file.ends_with("tests.rs"));
    files.push(root.join("../src/components/StagingPanel.svelte"));

    let searching: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let source = std::fs::read_to_string(file).unwrap();
            searches_for_a_conflict_in_text(&source)
                .into_iter()
                .map(|line| format!("{}: {}", file.display(), line.trim()))
                .collect::<Vec<_>>()
        })
        .collect();

    assert_eq!(
        searching,
        Vec::<String>::new(),
        "read trunk_git::conflict_stop instead"
    );
}
