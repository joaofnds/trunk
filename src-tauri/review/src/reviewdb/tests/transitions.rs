use crate::channel::Channel;
use crate::reviewdb;
use crate::submission::submit;
use crate::thread_state::ThreadState;
use trunk_git::error::Code;

use crate::reviewdb::tests::fixtures::comments::{held, submission};
use crate::reviewdb::tests::fixtures::stored::{only_review, shown_threads};
use crate::test_context::TestContext;

fn schema_rejects(column: &str, value: &str) {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("x"), 1_000).unwrap();

    let err = store
        .write(|tx| {
            tx.execute(
                &format!("UPDATE threads SET {column} = '{value}' WHERE id = ?1"),
                [&thread_id],
            )
            .map_err(crate::reviewdb::sqlite_error)
        })
        .unwrap_err();

    assert_eq!(err.code, Code::Store);
}

#[test]
fn a_human_cannot_claim_a_thread_was_addressed() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("x"), 1_000).unwrap();

    let err = store
        .write(|tx| {
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &thread_id,
                ThreadState::Addressed,
                Channel::Human,
                1_001,
            )
        })
        .unwrap_err();

    assert_eq!(err.code, Code::IllegalTransition);
}

#[test]
fn the_schema_rejects_a_state_outside_the_set() {
    schema_rejects("state", "sideways");
}

#[test]
fn the_schema_rejects_a_channel_outside_the_set() {
    schema_rejects("channel", "robot");
}

#[test]
fn the_schema_rejects_a_side_outside_the_set() {
    schema_rejects("side", "Sideways");
}

#[test]
fn a_held_thread_reads_pending_until_its_batch_is_sent() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, held("root"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;
    let before = shown_threads(&store, &canonical);

    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &review_id, 1_000))
        .unwrap();

    let after = shown_threads(&store, &canonical);
    assert!(
        before
            .iter()
            .find(|t| t.thread.id == thread_id)
            .unwrap()
            .thread
            .pending
    );
    assert!(
        !after
            .iter()
            .find(|t| t.thread.id == thread_id)
            .unwrap()
            .thread
            .pending
    );
}
