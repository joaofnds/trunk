use trunk_lib::operation::interactive_rebase::RebaseAction;
use trunk_lib::operation::interactive_rebase::RebaseTodoAction;

use crate::interactive_rebase::fixtures::history::four_commit_ctx;
use crate::interactive_rebase::fixtures::reading::summaries_newest_first;
use crate::interactive_rebase::fixtures::todo_rows::todo;

/// A todo row as the editor sends it over IPC.
fn wire_row(oid: &str, action: &str, summary: &str) -> String {
    serde_json::json!({ "oid": oid, "action": action, "summary": summary, "newMessage": null })
        .to_string()
}

#[test]
fn a_dropped_commit_survives_git_checking_for_missing_commits() {
    let (ctx, oids) = four_commit_ctx();
    ctx.repo()
        .config()
        .unwrap()
        .set_str("rebase.missingCommitsCheck", "error")
        .unwrap();

    ctx.start_interactive_rebase(
        Some(&oids[0].to_string()),
        &[
            todo(oids[1], RebaseAction::Drop, None),
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Pick, None),
        ],
    )
    .expect("a drop the user chose is not a commit missing by accident");

    assert_eq!(summaries_newest_first(&ctx), vec!["C4", "C3", "C1"]);
    assert!(!ctx.repo().path().join("rebase-merge").exists());
}

#[test]
fn a_summary_cannot_add_a_line_to_the_todo_git_runs() {
    let (ctx, oids) = four_commit_ctx();
    let marker = ctx.repo().workdir().unwrap().join("ran");
    let tampered: RebaseTodoAction = serde_json::from_str(&wire_row(
        &oids[2].to_string(),
        "pick",
        "C3\n\nexec touch ran",
    ))
    .unwrap();

    ctx.start_interactive_rebase(
        Some(&oids[0].to_string()),
        &[
            todo(oids[1], RebaseAction::Pick, None),
            tampered,
            todo(oids[3], RebaseAction::Pick, None),
        ],
    )
    .expect("the rebase itself is fine");

    assert!(
        !marker.exists(),
        "text after a commit's id must never become a command"
    );
}

macro_rules! an_editor_action_parses {
    ($($name:ident => $wire:literal, $action:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let row = wire_row("0000000000000000000000000000000000000000", $wire, "");

                let parsed: RebaseTodoAction = serde_json::from_str(&row).unwrap();

                assert_eq!(parsed.action, $action);
            }
        )*
    };
}

an_editor_action_parses! {
    the_editors_pick_parses_as_pick => "pick", RebaseAction::Pick;
    the_editors_reword_parses_as_reword => "reword", RebaseAction::Reword;
    the_editors_squash_parses_as_squash => "squash", RebaseAction::Squash;
    the_editors_drop_parses_as_drop => "drop", RebaseAction::Drop;
}

#[test]
fn an_action_git_would_run_as_a_command_is_rejected_at_the_boundary() {
    let row = wire_row("0000000000000000000000000000000000000000", "exec", "");

    let parsed = serde_json::from_str::<RebaseTodoAction>(&row);

    assert!(parsed.is_err(), "got {parsed:?}");
}
