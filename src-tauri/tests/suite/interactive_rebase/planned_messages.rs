//! What becomes of a message written before the rebase began once git stops on its commit.

use trunk_lib::operation::interactive_rebase::RebaseAction;

use crate::interactive_rebase::fixtures::reading::full_message_of_head;
use crate::interactive_rebase::fixtures::stopped::{
    conflicting_without_the_commit_before, rebase_to_the_conflict,
    rebase_to_the_conflict_in_a_terminal, resolve_the_conflict,
};

#[test]
fn is_the_one_shown_at_the_stop() {
    let ctx = conflicting_without_the_commit_before();

    rebase_to_the_conflict(&ctx, RebaseAction::Reword, "Planned");

    let shown = ctx.get_operation_state().rebase_message;
    assert_eq!(shown.as_deref(), Some("Planned"));
}

#[test]
fn gives_way_to_the_one_typed_at_the_stop_of_a_reword() {
    let ctx = conflicting_without_the_commit_before();
    rebase_to_the_conflict(&ctx, RebaseAction::Reword, "Planned");
    resolve_the_conflict(&ctx);

    ctx.rebase_continue(Some("Typed at the stop")).unwrap();

    assert_eq!(full_message_of_head(&ctx).trim(), "Typed at the stop");
}

#[test]
fn gives_way_to_the_one_typed_at_the_stop_of_a_squash() {
    let ctx = conflicting_without_the_commit_before();
    rebase_to_the_conflict(&ctx, RebaseAction::Squash, "Planned for both");
    resolve_the_conflict(&ctx);

    ctx.rebase_continue(Some("Typed for both")).unwrap();

    assert_eq!(full_message_of_head(&ctx).trim(), "Typed for both");
}

#[test]
fn is_forgotten_once_the_rebase_is_aborted() {
    let ctx = conflicting_without_the_commit_before();
    rebase_to_the_conflict(&ctx, RebaseAction::Reword, "Planned");
    ctx.rebase_abort().unwrap();
    rebase_to_the_conflict_in_a_terminal(&ctx);
    resolve_the_conflict(&ctx);

    ctx.rebase_continue(None).unwrap();

    assert_eq!(full_message_of_head(&ctx).trim(), "Conflicting");
}
