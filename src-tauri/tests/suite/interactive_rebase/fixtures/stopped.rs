use trunk_lib::operation::interactive_rebase::RebaseAction;

use crate::common::context::TestContext;
use crate::interactive_rebase::fixtures::history::without_commit_signing;
use crate::interactive_rebase::fixtures::reading::oids_oldest_first;
use crate::interactive_rebase::fixtures::todo_rows::todo;

/// A repository whose last commit conflicts once the one before it is dropped.
pub(crate) fn conflicting_without_the_commit_before() -> TestContext {
    conflicting_as("Conflicting")
}

/// The same repository, with `message` on the commit that conflicts.
pub(crate) fn conflicting_as(message: &str) -> TestContext {
    let ctx = TestContext::builder()
        .with_file("shared.txt", "one\n")
        .with_commit("Base")
        .with_file("other.txt", "other\n")
        .with_commit("Kept")
        .with_file("shared.txt", "two\n")
        .with_commit("Dropped")
        .with_file("shared.txt", "three\n")
        .with_commit(message)
        .build();
    without_commit_signing(&ctx);
    ctx
}

/// Rebases until the conflict of the last commit, which the plan gives `action` and `message`.
pub(crate) fn rebase_to_the_conflict(ctx: &TestContext, action: RebaseAction, message: &str) {
    let oids = oids_oldest_first(ctx);
    ctx.start_interactive_rebase(
        Some(oids[0].into()),
        &[
            todo(oids[1], RebaseAction::Pick, None),
            todo(oids[2], RebaseAction::Drop, None),
            todo(oids[3], action, Some(message)),
        ],
    )
    .expect("a conflict is a pause, not a failure");
}

/// Rebases until the same conflict as a terminal does, with no message planned.
pub(crate) fn rebase_to_the_conflict_in_a_terminal(ctx: &TestContext) {
    let base = oids_oldest_first(ctx)[0].to_string();
    let output = std::process::Command::new("git")
        .args(["rebase", "-i", &base])
        .current_dir(ctx.repo_path())
        .env(
            "GIT_SEQUENCE_EDITOR",
            "sed -i.bak '/Dropped$/s/^pick/drop/'",
        )
        .output()
        .unwrap();
    assert!(!output.status.success(), "the rebase stops on the conflict");
}

pub(crate) fn resolve_the_conflict(ctx: &TestContext) {
    std::fs::write(ctx.repo_path().join("shared.txt"), "three\n").unwrap();
    ctx.mark_resolved("shared.txt").unwrap();
}
