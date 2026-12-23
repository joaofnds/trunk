use trunk_git::error::Code;
use trunk_lib::commands::review::rendered_threads;
use trunk_review::channel::Channel;
use trunk_review::reviewdb;
use trunk_review::submission::submit;
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{held, submission};
use crate::reviewdb::fixtures::stored::only_review;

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
            .map_err(trunk_review::reviewdb::sqlite_error)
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
fn list_threads_reports_a_held_thread_until_its_batch_is_sent() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, held("root"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;
    let before = rendered_threads(&store, &canonical, None).unwrap();

    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &review_id, 1_000))
        .unwrap();

    let after = rendered_threads(&store, &canonical, None).unwrap();
    assert!(before.iter().find(|t| t.id == thread_id).unwrap().pending);
    assert!(!after.iter().find(|t| t.id == thread_id).unwrap().pending);
}

#[test]
fn list_threads_carries_the_human_allowed_transitions() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();

    let open = rendered_threads(&store, &canonical, None).unwrap();
    assert_eq!(
        open[0].allowed_transitions,
        vec![ThreadState::Done, ThreadState::Dismissed],
        "an open thread offers the two resolutions",
    );

    store
        .write(|tx| {
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &thread_id,
                ThreadState::Done,
                Channel::Human,
                1_001,
            )
        })
        .unwrap();
    let done = rendered_threads(&store, &canonical, None).unwrap();
    assert_eq!(
        done[0].allowed_transitions,
        vec![ThreadState::Open],
        "a done thread offers only reopen",
    );
}
