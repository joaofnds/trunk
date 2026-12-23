use trunk_lib::operation::interactive_rebase::RebaseAction;

use crate::interactive_rebase::fixtures::history::four_commit_ctx;
use crate::interactive_rebase::fixtures::reading::oids_oldest_first;
use crate::interactive_rebase::fixtures::reading::summaries_newest_first;
use crate::interactive_rebase::fixtures::todo_rows::todo;

#[test]
fn an_inclusive_rebase_applies_a_reordered_base_commit() {
    let (ctx, oids) = four_commit_ctx();
    let listing = ctx.get_rebase_todo(&oids[1].to_string(), true).unwrap();

    ctx.start_interactive_rebase(
        listing.base_oid.as_deref(),
        &[
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Pick, None),
            todo(oids[1], RebaseAction::Pick, None),
        ],
    )
    .expect("the reordered list should apply");

    assert_eq!(summaries_newest_first(&ctx), vec!["C2", "C4", "C3", "C1"]);
    assert!(
        !ctx.repo().path().join("rebase-merge").exists(),
        "the rebase should have run to completion"
    );
}

#[test]
fn an_inclusive_rebase_with_no_edits_leaves_history_untouched() {
    let (ctx, oids) = four_commit_ctx();
    let listing = ctx.get_rebase_todo(&oids[1].to_string(), true).unwrap();
    let before = oids_oldest_first(&ctx);

    ctx.start_interactive_rebase(
        listing.base_oid.as_deref(),
        &[
            todo(oids[1], RebaseAction::Pick, None),
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Pick, None),
        ],
    )
    .expect("an unedited list should apply");

    assert_eq!(oids_oldest_first(&ctx), before);
    assert!(
        !ctx.repo().path().join("rebase-merge").exists(),
        "an unedited rebase must not leave one in progress"
    );
}

#[test]
fn an_inclusive_rebase_from_the_root_reorders_the_root_commit() {
    let (ctx, oids) = four_commit_ctx();
    let listing = ctx.get_rebase_todo(&oids[0].to_string(), true).unwrap();

    ctx.start_interactive_rebase(
        listing.base_oid.as_deref(),
        &[
            todo(oids[1], RebaseAction::Pick, None),
            todo(oids[0], RebaseAction::Pick, None),
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Pick, None),
        ],
    )
    .expect("a rebase from the root should apply");

    assert_eq!(summaries_newest_first(&ctx), vec!["C4", "C3", "C1", "C2"]);
    assert!(
        !ctx.repo().path().join("rebase-merge").exists(),
        "the rebase should have run to completion"
    );
}
