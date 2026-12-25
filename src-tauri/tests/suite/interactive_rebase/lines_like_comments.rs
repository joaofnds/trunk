//! A line that begins with `#`, which git takes for a comment of its own wherever a rebase
//! opens an editor on the message.

use trunk_lib::operation::interactive_rebase::RebaseAction;

use crate::common::context::TestContext;
use crate::interactive_rebase::fixtures::history::four_commit_ctx;
use crate::interactive_rebase::fixtures::reading::full_message_of_head;
use crate::interactive_rebase::fixtures::stopped::{
    conflicting_as, rebase_to_the_conflict_in_a_terminal, resolve_the_conflict,
};
use crate::interactive_rebase::fixtures::todo_rows::todo;

const WITH_COMMENTS: &str = "#123 fix the crash\n\n# Steps\nrun it";

fn message_of_head(ctx: &TestContext) -> String {
    full_message_of_head(ctx).trim_end().to_owned()
}

#[test]
fn stays_in_a_reworded_message() {
    let (ctx, oids) = four_commit_ctx();

    ctx.start_interactive_rebase(
        Some(oids[2].into()),
        &[todo(oids[3], RebaseAction::Reword, Some(WITH_COMMENTS))],
    )
    .unwrap();

    assert_eq!(message_of_head(&ctx), WITH_COMMENTS);
}

#[test]
fn stays_in_a_squashed_message() {
    let (ctx, oids) = four_commit_ctx();

    ctx.start_interactive_rebase(
        Some(oids[1].into()),
        &[
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Squash, Some(WITH_COMMENTS)),
        ],
    )
    .unwrap();

    assert_eq!(message_of_head(&ctx), WITH_COMMENTS);
}

#[test]
fn stays_in_the_message_typed_at_a_stop() {
    let ctx = conflicting_as("Conflicting");
    rebase_to_the_conflict_in_a_terminal(&ctx);
    resolve_the_conflict(&ctx);

    ctx.rebase_continue(Some(WITH_COMMENTS)).unwrap();

    assert_eq!(message_of_head(&ctx), WITH_COMMENTS);
}

#[test]
fn is_shown_at_the_stop_without_the_list_of_conflicts_git_adds() {
    let ctx = conflicting_as(WITH_COMMENTS);

    rebase_to_the_conflict_in_a_terminal(&ctx);

    let shown = ctx.get_operation_state().rebase_message;
    assert_eq!(shown.as_deref(), Some(WITH_COMMENTS));
}

#[test]
fn stays_when_the_message_shown_at_the_stop_is_left_alone() {
    let ctx = conflicting_as(WITH_COMMENTS);
    rebase_to_the_conflict_in_a_terminal(&ctx);
    resolve_the_conflict(&ctx);

    ctx.rebase_continue(None).unwrap();

    assert_eq!(message_of_head(&ctx), WITH_COMMENTS);
}

/// Git finds the diff it can add under a message by the comment above it.
#[test]
fn of_gits_own_is_never_left_in_a_message_nobody_wrote() {
    let (ctx, oids) = four_commit_ctx();
    let mut config = ctx.repo().config().unwrap();
    config.set_bool("commit.verbose", true).unwrap();

    ctx.start_interactive_rebase(
        Some(oids[1].into()),
        &[
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Squash, None),
        ],
    )
    .unwrap();

    assert_eq!(message_of_head(&ctx), "C3\n\nC4");
}
