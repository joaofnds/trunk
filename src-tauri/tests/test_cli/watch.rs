use std::time::Duration;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, reviews, threads};
use trunk_review::target::{Scope, Target};

use crate::common::context::TestContext;
use crate::fixtures::binary::trunk_review_in;
use crate::fixtures::store::{published_thread_id, seed_reviews};
use crate::fixtures::watch_child::WatchChild;

#[test]
fn watch_emits_the_review_id_when_a_published_review_changes() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let watch = WatchChild::spawn(&ctx);

    let reply = trunk_review_in(
        ctx.repo_path(),
        &["reply", &thread_id, "waking the watcher"],
        ctx.data_dir(),
    );
    assert_eq!(reply.status.code(), Some(0));

    assert_eq!(
        watch.next_line(Duration::from_secs(10)).as_deref(),
        Some(published.as_str()),
        "the changed review's id, one line, nothing else",
    );
}

#[test]
fn watch_stays_silent_for_unsent_changes_and_drafts() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (unsent, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let watch = WatchChild::spawn(&ctx);

    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        store
            .write(|tx| {
                threads::insert(
                    tx,
                    &unsent,
                    threads::NewThread {
                        text: "unpublished edit".to_string(),
                        target: Target::None,
                        cached_excerpt: None,
                        delivery: Delivery::Hold,
                    },
                    600,
                )
            })
            .unwrap();
        trunk_review::reviewdb::drafts::autosave(
            &store,
            &canonical,
            &trunk_review::reviewdb::drafts::Draft {
                text: "typing…".to_string(),
                anchor: None,
                whole_file: false,
            },
            700,
        )
        .unwrap();
    }

    // Two visible replies are the barriers: every line a held edit or a draft
    // could print lands before the first reply's line, or in the same diff and
    // so before the second's.
    for text in ["now a real one", "and another"] {
        let reply = trunk_review_in(
            ctx.repo_path(),
            &["reply", &thread_id, text],
            ctx.data_dir(),
        );
        assert!(reply.status.success());
        assert_eq!(
            watch.next_line(Duration::from_secs(10)).as_deref(),
            Some(published.as_str()),
            "unsent edits and drafts must print nothing",
        );
    }
}

/// Unread is the app's own bookkeeping, so marking a reply seen rings the
/// store but tells the agent nothing.
#[test]
fn watch_stays_silent_when_the_app_marks_a_reply_seen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let watch = WatchChild::spawn_json(&ctx);
    trunk_review_in(
        ctx.repo_path(),
        &["reply", &thread_id, "an answer"],
        ctx.data_dir(),
    );
    let answered = watch.next_event();
    let answer_id = answered["reply"].as_str().unwrap().to_string();

    let marked = reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, &[answer_id]))
        .unwrap();
    assert_eq!(
        marked, 1,
        "the mark must write for its silence to mean anything"
    );

    // Two barriers, as for held edits: a line the mark printed lands before
    // the first barrier's line, or in the same diff and so before the second's.
    for barrier in ["the barrier", "and another"] {
        trunk_review_in(
            ctx.repo_path(),
            &["reply", &thread_id, barrier],
            ctx.data_dir(),
        );
        let next = watch.next_event();
        assert_eq!(
            (&next["event"], &next["text"]),
            (
                &serde_json::json!("reply_added"),
                &serde_json::json!(barrier)
            ),
            "the mark must print nothing before the barrier's own event",
        );
    }
}

#[test]
fn watch_json_reports_a_retitle_before_the_thread_change_written_with_it() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let watch = WatchChild::spawn_json(&ctx);

    store
        .write(|tx| {
            reviews::rename(tx, &canonical, &published, "renamed", 900)?;
            threads::edit(tx, &canonical, &thread_id, "reworded", 900)
        })
        .unwrap();
    let events = [watch.next_event(), watch.next_event()];

    assert_eq!(
        events,
        [
            serde_json::json!({
                "event": "review_retitled",
                "review": published,
                "title": "renamed",
            }),
            serde_json::json!({
                "event": "thread_edited",
                "review": published,
                "thread": thread_id,
                "text": "reworded",
            }),
        ],
    );
}

/// `--json` exists so a harness never refetches and rediffs: each line is one
/// self-contained event carrying the change's full data.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn watch_json_streams_the_events_full_data() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let watch = WatchChild::spawn_json(&ctx);

    trunk_review_in(
        ctx.repo_path(),
        &["reply", &thread_id, "here is what I did"],
        ctx.data_dir(),
    );
    let event = watch.next_event();
    assert_eq!(event["event"], "reply_added");
    assert_eq!(event["review"], published.as_str());
    assert_eq!(event["thread"], thread_id.as_str());
    assert_eq!(event["channel"], "agent");
    assert_eq!(event["text"], "here is what I did");

    trunk_review_in(ctx.repo_path(), &["address", &thread_id], ctx.data_dir());
    let event = watch.next_event();
    assert_eq!(event["event"], "thread_state_changed");
    assert_eq!(event["thread"], thread_id.as_str());
    assert_eq!(event["from"], "open");
    assert_eq!(event["to"], "addressed");

    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        store
            .write(|tx| {
                threads::insert(
                    tx,
                    &published,
                    threads::NewThread {
                        text: "new comment on a line".to_string(),
                        target: Target::Diff {
                            anchor: trunk_review::anchor::Anchor {
                                commit_oid: "abc123def456".to_string(),
                                file_path: "src/deep/file.rs".to_string(),
                                source: trunk_review::anchor::Source::Diff,
                                side: trunk_review::anchor::Side::New,
                                start_line: 4,
                                end_line: 9,
                            },
                            scope: Scope::Lines,
                        },
                        cached_excerpt: None,
                        delivery: Delivery::Send,
                    },
                    5_000,
                )
            })
            .unwrap();
    }
    let event = watch.next_event();
    assert_eq!(event["event"], "thread_added");
    assert_eq!(event["review"], published.as_str());
    assert_eq!(event["text"], "new comment on a line");
    assert_eq!(event["state"], "open");
    assert_eq!(event["anchor"]["file_path"], "src/deep/file.rs");
    assert_eq!(event["anchor"]["start_line"], 4);
    assert_eq!(event["anchor"]["end_line"], 9);
    assert!(event.get("content_pin").is_none(), "{event:?}");
}
