use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, reviews, threads};

use crate::common::context::TestContext;
use crate::fixtures::store::{published_thread_id, seed_reviews};
use crate::fixtures::threads::seed_anchored_thread;
use crate::fixtures::watch_child::WatchChild;

#[test]
fn watch_json_reports_a_deleted_reply_and_thread() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    seed_anchored_thread(&ctx, &published);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let reply_id = store
        .write(|tx| {
            trunk_review::reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "sent by mistake",
                Channel::Human,
                Delivery::Send,
                5_000,
            )
        })
        .unwrap();
    let watch = WatchChild::spawn_json(&ctx);

    store
        .write(|tx| trunk_review::reviewdb::replies::delete(tx, &canonical, &reply_id))
        .unwrap();
    let reply_deleted = watch.next_event();
    store
        .write(|tx| threads::delete(tx, &canonical, &thread_id))
        .unwrap();
    let thread_deleted = watch.next_event();

    assert_eq!(
        reply_deleted,
        serde_json::json!({
            "event": "reply_deleted",
            "review": published,
            "thread": thread_id,
            "reply": reply_id,
        }),
    );
    assert_eq!(
        thread_deleted,
        serde_json::json!({
            "event": "thread_deleted",
            "review": published,
            "thread": thread_id,
        }),
    );
}

#[test]
fn watch_json_reports_a_review_gone_once_its_last_sent_thread_is_deleted() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let watch = WatchChild::spawn_json(&ctx);

    store
        .write(|tx| threads::delete(tx, &canonical, &thread_id))
        .unwrap();
    let gone = watch.next_event();

    assert_eq!(
        gone,
        serde_json::json!({ "event": "review_deleted", "review": published }),
    );
}

#[test]
fn watch_json_reports_an_archived_review_and_unrolls_it_once_unarchived() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let watch = WatchChild::spawn_json(&ctx);

    store
        .write(|tx| reviews::archive(tx, &canonical, &published, 5_000))
        .unwrap();
    let archived = watch.next_event();
    store
        .write(|tx| reviews::unarchive(tx, &canonical, &published, 6_000))
        .unwrap();
    let back = watch.next_event();
    let thread = watch.next_event();

    assert_eq!(
        archived,
        serde_json::json!({ "event": "review_archived", "review": published }),
    );
    assert_eq!(back["event"], "review_added", "{back}");
    assert_eq!(back["review"], published.as_str());
    assert_eq!(thread["event"], "thread_added", "{thread}");
    assert_eq!(thread["thread"], thread_id.as_str());
}
