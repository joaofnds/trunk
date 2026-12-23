use trunk_git::error::Code;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::submission::submit;
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::fixtures::comments::submission;
use crate::fixtures::sent_review::sent_review_with;
use crate::fixtures::stored::only_review;

#[test]
fn editing_human_text_leaves_state_untouched() {
    let (ctx, store, review_id, thread_id) = sent_review_with(ThreadState::Addressed);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, &thread_id, "edited", 1_002))
        .unwrap();

    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &review_id, Channel::Human))
        .unwrap();
    assert_eq!(
        threads[0].state,
        ThreadState::Addressed,
        "a text edit never changes state",
    );
}

#[test]
fn editing_an_agent_reply_is_refused() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("x"), 1_000).unwrap();
    let reply_id = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "agent reply",
                Channel::Agent,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap();

    let err = store
        .write(|tx| reviewdb::replies::edit(tx, &canonical, &reply_id, "hacked", 1_002))
        .unwrap_err();

    assert_eq!(err.code, Code::NotEditable);
}

#[test]
fn editing_an_agent_thread_is_refused() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("x"), 1_000).unwrap();

    // A thread can only be agent-authored through a hand-edited row today (the
    // CLI, milestone 3's only agent writer, does not exist yet) — probe the
    // same refusal directly against the schema, matching the store's own
    // CHECK-rejection tests.
    store
        .write(|tx| {
            tx.execute(
                "UPDATE threads SET channel = 'agent' WHERE id = ?1",
                [&thread_id],
            )
            .map_err(trunk_review::reviewdb::sqlite_error)
        })
        .unwrap();

    let err = store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, &thread_id, "hacked", 1_002))
        .unwrap_err();

    assert_eq!(err.code, Code::NotEditable);
}

#[test]
fn editing_a_thread_targets_it_by_id() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("first"), 1_000).unwrap();
    submit(&store, &canonical, submission("second"), 2_000).unwrap();
    let id = only_review(&store, &canonical).id;
    let target = store
        .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
        .unwrap()[0]
        .id
        .clone();

    store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, &target, "first (edited)", 3_000))
        .unwrap();

    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
        .unwrap();
    assert_eq!(threads[0].text, "first (edited)");
    assert_eq!(threads[1].text, "second", "the other thread is untouched");
}

#[test]
fn editing_an_unknown_thread_is_not_found() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("untouched"), 1_000).unwrap();

    let err = store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, "no-such-id", "ignored", 2_000))
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
    let id = only_review(&store, &canonical).id;
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
            .unwrap()[0]
            .text,
        "untouched",
    );
}
