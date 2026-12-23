use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, reviews, threads};
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::fixtures::store::seed_reviews;
use crate::fixtures::threads::{seed_current_file_thread, seed_whole_file_thread};
use crate::fixtures::watch_child::WatchChild;

#[test]
fn watch_json_locates_a_current_file_thread_by_its_content_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let watch = WatchChild::spawn_json(&ctx);

    seed_current_file_thread(&ctx, &published, false);

    let event = watch.next_event();
    assert_eq!(
        event,
        serde_json::json!({
            "event": "thread_added",
            "review": published,
            "thread": event["thread"],
            "state": "open",
            "text": "this constant needs a name",
            "content_pin": {
                "file_path": "a.txt",
                "block": "one",
                "ordinal": 0,
                "start_line": 1,
                "end_line": 1,
            },
        }),
    );
}

#[test]
fn watch_json_marks_a_whole_file_thread_and_leaves_out_the_file() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let watch = WatchChild::spawn_json(&ctx);

    seed_whole_file_thread(&ctx, &published);

    let event = watch.next_event();
    assert_eq!(
        event,
        serde_json::json!({
            "event": "thread_added",
            "review": published,
            "thread": event["thread"],
            "state": "open",
            "text": "split this file up",
            "content_pin": { "file_path": "a.txt", "start_line": 1, "end_line": 3 },
            "whole_file": true,
        }),
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn watch_json_omits_the_content_pin_on_commit_level_and_target_less_threads() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (unsent, _) = seed_reviews(&ctx);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let (commit_level, target_less) = store
        .write(|tx| {
            let commit_level = threads::insert(
                tx,
                &unsent,
                threads::NewThread {
                    text: "about the whole commit".to_string(),
                    target: Target::Commit("abc123def456".to_string()),
                    cached_excerpt: None,
                    delivery: Delivery::Hold,
                },
                600,
            )?;
            let target_less = threads::insert(
                tx,
                &unsent,
                threads::NewThread {
                    text: "about nothing in particular".to_string(),
                    target: Target::None,
                    cached_excerpt: None,
                    delivery: Delivery::Hold,
                },
                601,
            )?;
            Ok((commit_level, target_less))
        })
        .unwrap();
    let watch = WatchChild::spawn_json(&ctx);

    store
        .write(|tx| reviews::send_batch(tx, &canonical, &unsent, 700))
        .unwrap();

    let events: Vec<serde_json::Value> = (0..3).map(|_| watch.next_event()).collect();
    let added = |thread: &str| {
        events
            .iter()
            .find(|e| e["event"] == "thread_added" && e["thread"] == thread)
            .unwrap_or_else(|| panic!("no thread_added for {thread}: {events:?}"))
    };
    assert_eq!(
        added(&commit_level),
        &serde_json::json!({
            "event": "thread_added",
            "review": unsent,
            "thread": commit_level,
            "state": "open",
            "text": "about the whole commit",
            "commit_oid": "abc123def456",
        }),
    );
    assert_eq!(
        added(&target_less),
        &serde_json::json!({
            "event": "thread_added",
            "review": unsent,
            "thread": target_less,
            "state": "open",
            "text": "about nothing in particular",
        }),
    );
}
