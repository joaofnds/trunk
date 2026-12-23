use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::reviews::ReviewState;
use trunk_review::submission::submit;
use trunk_review::target::Target;
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::held;
use crate::reviewdb::fixtures::sent_review::sent_review_with;
use crate::reviewdb::fixtures::stored::only_review;

/// Marks a thread as pointing at code that is gone. The real pass needs the
/// repository to move, which is not what these tests are about.
fn mark_stale(store: &Store, thread_id: &ThreadId) {
    store
        .write(|tx| {
            tx.execute("UPDATE threads SET stale = 1 WHERE id = ?1", [thread_id])
                .map_err(reviewdb::sqlite_error)
        })
        .unwrap();
}

fn add_thread(store: &Store, review_id: &ReviewId, text: &str, delivery: Delivery) -> ThreadId {
    store
        .write(|tx| {
            reviewdb::threads::insert(
                tx,
                review_id,
                reviewdb::threads::NewThread {
                    text: text.to_string(),
                    target: Target::None,
                    cached_excerpt: None,
                    delivery,
                },
                1_003,
            )
        })
        .unwrap()
}

#[test]
fn a_review_with_nothing_sent_is_settled() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit(&store, &canonical, held("x"), 1_000).unwrap();

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Settled,
        "a held thread waits on nobody until it is sent",
    );
}

#[test]
fn a_sent_open_thread_makes_the_review_open() {
    let (ctx, store, _, _) = sent_review_with(ThreadState::Open);

    let canonical = ctx.repo_path().canonicalize().unwrap();
    assert_eq!(only_review(&store, &canonical).state, ReviewState::Open);
}

#[test]
fn an_addressed_thread_keeps_the_review_open() {
    let (ctx, store, _, _) = sent_review_with(ThreadState::Addressed);

    let canonical = ctx.repo_path().canonicalize().unwrap();
    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Open,
        "an addressed thread still waits on the user",
    );
}

#[test]
fn a_review_with_every_thread_resolved_is_settled() {
    let (ctx, store, _, _) = sent_review_with(ThreadState::Done);

    let canonical = ctx.repo_path().canonicalize().unwrap();
    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Settled,
        "resolving the only open thread settles the review with no explicit gesture",
    );
}

#[test]
fn a_review_whose_every_unresolved_thread_is_stale_is_stale() {
    let (ctx, store, review_id, first) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let second = add_thread(&store, &review_id, "and this", Delivery::Send);

    mark_stale(&store, &first);
    mark_stale(&store, &second);

    assert_eq!(only_review(&store, &canonical).state, ReviewState::Stale);
}

#[test]
fn one_fresh_unresolved_thread_keeps_a_partly_stale_review_open() {
    let (ctx, store, review_id, first) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    add_thread(&store, &review_id, "still here", Delivery::Send);

    mark_stale(&store, &first);

    assert_eq!(only_review(&store, &canonical).state, ReviewState::Open);
}

#[test]
fn a_stale_resolved_thread_leaves_the_review_settled() {
    let (ctx, store, _, thread_id) = sent_review_with(ThreadState::Done);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    mark_stale(&store, &thread_id);

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Settled,
        "staleness speaks only for threads still waiting on someone",
    );
}

#[test]
fn a_held_open_thread_leaves_a_settled_review_settled() {
    let (ctx, store, review_id, _) = sent_review_with(ThreadState::Done);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    add_thread(&store, &review_id, "not sent yet", Delivery::Hold);

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Settled,
        "the state reads only what the agent was sent",
    );
}

#[test]
fn a_held_fresh_thread_leaves_a_stale_review_stale() {
    let (ctx, store, review_id, thread_id) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    mark_stale(&store, &thread_id);

    add_thread(&store, &review_id, "not sent yet", Delivery::Hold);

    assert_eq!(only_review(&store, &canonical).state, ReviewState::Stale);
}

#[test]
fn reopening_a_thread_makes_a_settled_review_open() {
    let (ctx, store, _, thread_id) = sent_review_with(ThreadState::Done);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    store
        .write(|tx| {
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &thread_id,
                ThreadState::Open,
                Channel::Human,
                1_002,
            )
        })
        .unwrap();

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Open,
        "reopening a thread in a settled review flips it back to open",
    );
}

#[test]
fn a_new_thread_in_a_settled_review_makes_it_open() {
    let (ctx, store, review_id, _) = sent_review_with(ThreadState::Done);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    assert_eq!(only_review(&store, &canonical).state, ReviewState::Settled);

    add_thread(&store, &review_id, "one more thing", Delivery::Send);

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Open,
        "a new thread in a settled review makes it open again",
    );
}

#[test]
fn sending_an_all_resolved_batch_derives_settled() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, held("x"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;

    // Resolve BEFORE sending: the review derives directly to settled the
    // moment the batch is sent, with no intermediate `open`.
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
    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &review_id, 1_002))
        .unwrap();

    assert_eq!(only_review(&store, &canonical).state, ReviewState::Settled);
}
