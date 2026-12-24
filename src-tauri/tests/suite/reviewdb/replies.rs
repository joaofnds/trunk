use crate::common::rendered_threads::rendered_threads;
use trunk_git::error::Code;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::submission::submit;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{held, human_reply, reply_from, submission};
use crate::reviewdb::fixtures::stored::{only_review, seen};

#[test]
fn a_reply_survives_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let thread_id = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let id = submit(&store, &canonical, submission("root"), 1_000).unwrap();
        store
            .write(|tx| {
                reviewdb::replies::add(
                    tx,
                    &canonical,
                    &id,
                    "a reply",
                    Channel::Human,
                    Delivery::Send,
                    1_001,
                )
            })
            .unwrap();
        id
    };

    let reopened = reviewdb::open(ctx.data_dir()).unwrap();
    let replies = reopened
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    let replies = replies.get(&thread_id).cloned().unwrap_or_default();

    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].text, "a reply");
    assert_eq!(replies[0].channel, Channel::Human);
    assert_eq!(replies[0].thread_id, thread_id);
}

#[test]
fn deleting_a_held_thread_cascades_to_replies() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, held("root"), 1_000).unwrap();
    store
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
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &thread_id))
        .unwrap();

    let replies = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    assert!(
        replies.get(&thread_id).is_none_or(std::vec::Vec::is_empty),
        "deleting a thread must take its replies with it (ON DELETE CASCADE)",
    );
}

#[test]
fn each_thread_gets_only_its_own_replies() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let a = submit(&store, &canonical, submission("thread a"), 1_000).unwrap();
    let b = submit(&store, &canonical, submission("thread b"), 1_001).unwrap();
    human_reply(&store, &canonical, &a, "reply on a");
    human_reply(&store, &canonical, &b, "reply on b");

    let by_thread = store
        .read(|c| reviewdb::replies::list_for_threads(c, &[a.clone(), b.clone()], Channel::Human))
        .unwrap();

    let texts = |thread: &ThreadId| -> Vec<&str> {
        by_thread[thread]
            .iter()
            .map(|reply| reply.text.as_str())
            .collect()
    };
    assert_eq!(texts(&a), ["reply on a"]);
    assert_eq!(texts(&b), ["reply on b"]);
}

#[test]
fn replies_keep_their_insertion_order_within_one_second() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();

    human_reply(&store, &canonical, &thread_id, "first");
    human_reply(&store, &canonical, &thread_id, "second");
    human_reply(&store, &canonical, &thread_id, "third");

    let by_thread = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    let texts: Vec<&str> = by_thread[&thread_id]
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(texts, vec!["first", "second", "third"]);
}

#[test]
fn an_agent_reply_arrives_unseen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();

    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Agent);

    assert!(!seen(&store, &thread_id, &reply_id));
}

#[test]
fn a_human_reply_arrives_seen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();

    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Human);

    assert!(seen(&store, &thread_id, &reply_id));
}

#[test]
fn marking_an_agent_reply_seen_reads_it_back_seen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();
    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Agent);

    let changed = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, std::slice::from_ref(&reply_id)))
        .unwrap();

    assert_eq!(changed, 1);
    assert!(seen(&store, &thread_id, &reply_id));
}

#[test]
fn marking_a_seen_reply_again_changes_nothing() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();
    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Agent);
    let ids = [reply_id];
    store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, &ids))
        .unwrap();

    let changed = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, &ids))
        .unwrap();

    assert_eq!(changed, 0);
}

#[test]
fn marking_seen_leaves_another_repositorys_reply_unseen() {
    let ctx = TestContext::new_empty();
    let other = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let other_thread = submit(&store, &other_canonical, submission("root"), 1_000).unwrap();
    let other_reply = reply_from(&store, &other_canonical, &other_thread, Channel::Agent);

    let changed = store
        .write(|tx| {
            reviewdb::replies::mark_seen(tx, &canonical, std::slice::from_ref(&other_reply))
        })
        .unwrap();

    assert_eq!(changed, 0);
    assert!(!seen(&store, &other_thread, &other_reply));
}

#[test]
fn marking_seen_leaves_a_human_reply_the_store_holds_unseen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();
    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Human);
    rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .execute("UPDATE replies SET seen = 0 WHERE id = ?1", [&reply_id])
        .unwrap();

    let changed = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, std::slice::from_ref(&reply_id)))
        .unwrap();

    assert_eq!(
        changed, 0,
        "only the app showing an agent reply marks it seen"
    );
    assert!(!seen(&store, &thread_id, &reply_id));
}

#[test]
fn marking_no_replies_seen_changes_nothing() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let changed = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, &[]))
        .unwrap();

    assert_eq!(changed, 0);
}

#[test]
fn a_ui_reply_is_attributed_human() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("root"), 1_000).unwrap();

    store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "a reply",
                Channel::Human,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();
    let thread = threads.iter().find(|t| t.id == thread_id).unwrap();
    assert_eq!(thread.replies.len(), 1);
    assert_eq!(thread.replies[0].channel, Channel::Human);
    assert_eq!(thread.replies[0].text, "a reply");
}

#[test]
fn a_reply_aimed_at_another_repos_thread_is_refused() {
    let ctx = TestContext::new_empty();
    let other = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let other_thread_id = submit(&store, &other_canonical, submission("root"), 1_000).unwrap();

    let err = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &other_thread_id,
                "planted",
                Channel::Human,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
}

#[test]
fn a_published_review_still_accepts_a_reply_and_a_text_edit() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, held("x"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;
    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &review_id, 1_000))
        .unwrap();

    let reply_id = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "a reply",
                Channel::Human,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap();
    store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, &thread_id, "edited root", 1_002))
        .unwrap();
    store
        .write(|tx| reviewdb::replies::edit(tx, &canonical, &reply_id, "edited reply", 1_002))
        .unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();
    let thread = threads.iter().find(|t| t.id == thread_id).unwrap();
    assert_eq!(thread.text, "edited root");
    assert_eq!(thread.replies[0].text, "edited reply");
}
