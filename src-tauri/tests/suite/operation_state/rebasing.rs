use trunk_lib::operation::in_progress::OperationType;

use crate::common::context::TestContext;
use crate::operation_state::fixtures::diverged::diverged_on_one_file;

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

    let info = ctx.get_operation_state();
    assert_eq!(info.op_type, OperationType::None);
}

/// `git rebase --continue` and `--skip` open the commit-message editor. The app
/// has no terminal to run one in, so an editor taken from the user's settings
/// would wait there forever.
mod with_an_editor_configured_that_cannot_run {
    use super::*;

    fn fail_every_editor(ctx: &TestContext) {
        ctx.repo()
            .config()
            .unwrap()
            .set_str("core.editor", "false")
            .unwrap();
    }

    /// Start a rebase that stops on its first commit and rewords its second.
    fn stop_a_rebase_before_a_reword(ctx: &TestContext) {
        let reword_the_second = "awk 'NR==2 && /^pick/ { sub(/^pick/, \"reword\") } { print }' \
            \"$1\" > \"$1.new\" && mv \"$1.new\" \"$1\"";
        let editor = ctx.data_dir().join("sequence-editor.sh");
        std::fs::write(&editor, reword_the_second).unwrap();
        std::process::Command::new("git")
            .args(["rebase", "-i", "main"])
            .current_dir(ctx.repo_path())
            .env("GIT_SEQUENCE_EDITOR", format!("sh {}", editor.display()))
            .env("GIT_EDITOR", "true")
            .output()
            .unwrap();
    }

    #[test]
    fn a_rebase_continues_once_its_conflict_is_resolved() {
        let ctx = diverged_on_one_file();
        fail_every_editor(&ctx);
        ctx.rebase_branch("main").unwrap();
        assert_eq!(ctx.get_operation_state().op_type, OperationType::Rebase);
        std::fs::write(ctx.repo_path().join("file.txt"), "resolved content\n").unwrap();
        ctx.mark_resolved("file.txt").unwrap();

        ctx.rebase_continue(None).unwrap();

        assert_eq!(ctx.get_operation_state().op_type, OperationType::None);
    }

    #[test]
    fn a_rebase_skips_a_commit_with_a_reword_after_it() {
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
        fail_every_editor(&ctx);
        stop_a_rebase_before_a_reword(&ctx);
        assert_eq!(ctx.get_operation_state().op_type, OperationType::Rebase);

        ctx.rebase_skip().unwrap();

        assert_eq!(ctx.get_operation_state().op_type, OperationType::None);
    }
}
