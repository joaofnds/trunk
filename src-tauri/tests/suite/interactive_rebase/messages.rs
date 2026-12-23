use trunk_lib::operation::interactive_rebase::RebaseAction;

use crate::common::context::TestContext;
use crate::interactive_rebase::fixtures::history::without_commit_signing;
use crate::interactive_rebase::fixtures::reading::full_message_of_head;
use crate::interactive_rebase::fixtures::reading::oids_oldest_first;
use crate::interactive_rebase::fixtures::reading::summaries_newest_first;
use crate::interactive_rebase::fixtures::todo_rows::todo;

/// Five commits, each touching its own file, so nothing conflicts.
fn five_commit_ctx() -> (TestContext, Vec<git2::Oid>) {
    let ctx = TestContext::builder()
        .with_file("f1.txt", "one")
        .with_commit("First commit")
        .with_file("f2.txt", "two")
        .with_commit("Second commit")
        .with_file("f3.txt", "three")
        .with_commit("Third commit")
        .with_file("f4.txt", "four")
        .with_commit("Fourth commit")
        .with_file("f5.txt", "five")
        .with_commit("Fifth commit")
        .build();
    without_commit_signing(&ctx);
    let oids = oids_oldest_first(&ctx);
    (ctx, oids)
}

#[test]
fn a_squash_without_a_message_does_not_steal_the_next_rewords_message() {
    let (ctx, oids) = five_commit_ctx();

    ctx.start_interactive_rebase(
        Some(&oids[0].to_string()),
        &[
            todo(oids[1], RebaseAction::Pick, None),
            todo(oids[2], RebaseAction::Squash, None),
            todo(oids[3], RebaseAction::Reword, Some("Reworded fourth")),
            todo(oids[4], RebaseAction::Pick, None),
        ],
    )
    .expect("rebase should complete");

    let summaries = summaries_newest_first(&ctx);
    assert_eq!(
        summaries[1], "Reworded fourth",
        "the reworded commit must get the message the user typed for it, got {summaries:?}"
    );
    assert_eq!(
        summaries[2], "Second commit",
        "a squash with no new message keeps git's combined default, got {summaries:?}"
    );
}

#[test]
fn a_squash_run_does_not_leave_a_message_behind_for_a_later_reword() {
    let (ctx, oids) = five_commit_ctx();

    ctx.start_interactive_rebase(
        Some(&oids[0].to_string()),
        &[
            todo(oids[1], RebaseAction::Pick, None),
            todo(oids[2], RebaseAction::Squash, Some("Combined A")),
            todo(oids[3], RebaseAction::Squash, Some("Combined B")),
            todo(oids[4], RebaseAction::Reword, Some("Reworded fifth")),
        ],
    )
    .expect("rebase should complete");

    let summaries = summaries_newest_first(&ctx);
    assert_eq!(
        summaries[0], "Reworded fifth",
        "the reword must get its own message, not a leftover from the squash run, got {summaries:?}"
    );
    assert_eq!(
        summaries[1], "Combined B",
        "one squash run produces one message — the last one the user edited, got {summaries:?}"
    );
}

#[test]
fn a_message_survives_a_conflict_and_lands_when_the_rebase_continues() {
    // Every commit rewrites the same file, so omitting one makes the next conflict.
    let ctx = TestContext::builder()
        .with_file("g.txt", "one\n")
        .with_commit("G1 commit")
        .with_file("g.txt", "two\n")
        .with_commit("G2 commit")
        .with_file("g.txt", "three\n")
        .with_commit("G3 commit")
        .with_file("g.txt", "four\n")
        .with_commit("G4 commit")
        .build();
    without_commit_signing(&ctx);
    let oids = oids_oldest_first(&ctx);

    // G2 is dropped, so G3 cannot apply cleanly.
    ctx.start_interactive_rebase(
        Some(&oids[0].to_string()),
        &[
            todo(oids[1], RebaseAction::Drop, None),
            todo(oids[2], RebaseAction::Pick, None),
            todo(
                oids[3],
                RebaseAction::Reword,
                Some("Reworded after the conflict"),
            ),
        ],
    )
    .expect("a conflicted rebase reports the pause, not an error");

    assert!(
        ctx.repo().path().join("rebase-merge").exists(),
        "the rebase should be paused on the conflict"
    );

    {
        let repo = ctx.repo();
        std::fs::write(repo.workdir().unwrap().join("g.txt"), "three\n").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("g.txt")).unwrap();
        index.write().unwrap();
    }

    ctx.rebase_continue(None).expect("continue should finish");

    let summaries = summaries_newest_first(&ctx);
    assert_eq!(
        summaries[0], "Reworded after the conflict",
        "a message queued before the conflict must still be applied afterwards, got {summaries:?}"
    );
}

#[test]
fn a_skipped_commit_does_not_hand_its_message_to_another_commit() {
    // G4 re-applies G2's content, so dropping G3 makes it an empty pick.
    let ctx = TestContext::builder()
        .with_file("a.txt", "base\n")
        .with_commit("E1 commit")
        .with_file("z.txt", "one\n")
        .with_commit("E2 commit")
        .with_file("z.txt", "two\n")
        .with_commit("E3 commit")
        .with_file("z.txt", "one\n")
        .with_commit("E4 commit")
        .build();
    without_commit_signing(&ctx);
    let oids = oids_oldest_first(&ctx);

    ctx.start_interactive_rebase(
        Some(&oids[0].to_string()),
        &[
            todo(oids[1], RebaseAction::Pick, None),
            todo(oids[2], RebaseAction::Drop, None),
            todo(oids[3], RebaseAction::Reword, Some("Reworded fourth")),
        ],
    )
    .expect("an empty pick reports the pause, not an error");

    ctx.rebase_skip().expect("skip should finish the rebase");

    let summaries = summaries_newest_first(&ctx);
    assert!(
        !summaries.contains(&"Reworded fourth".to_string()),
        "a skipped commit's message must not land on any other commit, got {summaries:?}"
    );
    assert_eq!(
        summaries[0], "E2 commit",
        "the commit before the skipped one keeps its own message, got {summaries:?}"
    );
}

#[test]
fn a_squash_with_no_message_anywhere_keeps_gits_combined_default() {
    let (ctx, oids) = five_commit_ctx();

    ctx.start_interactive_rebase(
        Some(&oids[0].to_string()),
        &[
            todo(oids[1], RebaseAction::Pick, None),
            todo(oids[2], RebaseAction::Squash, None),
            todo(oids[3], RebaseAction::Drop, None),
            todo(oids[4], RebaseAction::Drop, None),
        ],
    )
    .expect("rebase should complete");

    let message = full_message_of_head(&ctx);
    assert!(
        message.contains("Second commit") && message.contains("Third commit"),
        "both original messages belong in the combined default, got {message:?}"
    );
}
