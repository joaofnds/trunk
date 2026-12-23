use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::ids::{ReplyId, ThreadId};
use trunk_review::submission::submit;
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::submission;
use crate::reviewdb::fixtures::sent_review::sent_review_with;
use crate::reviewdb::fixtures::stored::only_review;

#[test]
fn deleting_a_published_thread_removes_it() {
    let (ctx, store, _, thread_id) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &thread_id))
        .unwrap();

    let review_id = only_review(&store, &canonical).id;
    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &review_id, Channel::Human))
        .unwrap();
    assert!(threads.is_empty(), "{threads:?}");
}

#[test]
fn deleting_a_published_reply_removes_it() {
    let (ctx, store, _, thread_id) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let reply_id = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "a reply",
                Channel::Human,
                Delivery::Send,
                1_002,
            )
        })
        .unwrap();

    store
        .write(|tx| reviewdb::replies::delete(tx, &canonical, &reply_id))
        .unwrap();

    let replies = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    assert!(replies.get(&thread_id).is_none_or(Vec::is_empty));
}

#[test]
fn deleting_a_held_reply_removes_it() {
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
                "a reply",
                Channel::Human,
                Delivery::Hold,
                1_001,
            )
        })
        .unwrap();

    store
        .write(|tx| reviewdb::replies::delete(tx, &canonical, &reply_id))
        .unwrap();

    let replies = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    assert!(replies.get(&thread_id).is_none_or(Vec::is_empty));
}

#[test]
fn deleting_an_unknown_reply_is_an_idempotent_no_op() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    store
        .write(|tx| reviewdb::replies::delete(tx, &canonical, &ReplyId::from("MISSING1")))
        .unwrap();
}

#[test]
fn deleting_an_unknown_thread_is_an_idempotent_no_op() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("survivor"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &ThreadId::from("no-such-id")))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
            .unwrap()
            .len(),
        1,
    );
}
