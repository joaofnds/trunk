use std::time::Duration;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::ReplyId;
use trunk_review::reviewdb::threads::{self, NewThread};
use trunk_review::reviewdb::{self, reviews};

use crate::cli::fixtures::binary::review_cli;
use crate::cli::fixtures::comments::{add_comment, comment, comment_on, lines_of, on_lines};
use crate::cli::fixtures::store::{published_thread_id, repo_with_one_file, seed_reviews};
use crate::cli::fixtures::watch_child::WatchChild;
use crate::common::context::TestContext;

#[test]
fn watch_emits_the_review_id_when_a_published_review_changes() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let watch = WatchChild::spawn(&ctx);

    let reply = review_cli(&ctx, &["reply", thread_id.as_str(), "waking the watcher"]);
    assert_eq!(reply.status.code(), Some(0));

    assert_eq!(
        watch.next_line(Duration::from_secs(10)).as_deref(),
        Some(published.as_str()),
        "the changed review's id, one line, nothing else",
    );
}

#[test]
fn watch_stays_silent_for_unsent_changes_and_drafts() {
    let ctx = repo_with_one_file();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (unsent, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let watch = WatchChild::spawn(&ctx);

    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        add_comment(
            &ctx,
            &unsent,
            NewThread {
                delivery: Delivery::Hold,
                ..comment("unpublished edit")
            },
            600,
        );
        trunk_review::reviewdb::drafts::autosave(
            &store,
            &canonical,
            &trunk_review::reviewdb::drafts::Draft {
                text: "typing…".to_string(),
                commit_oid: None,
                lines: lines_of("a.txt", 1..=1),
                whole_file: false,
            },
            700,
        )
        .unwrap();
    }

    // Two visible replies are the barriers: every line a held edit or a draft
    // could print lands before the first reply's line, or in the same diff and
    // so before the second's.
    let printed = ["now a real one", "and another"].map(|text| {
        let reply = review_cli(&ctx, &["reply", thread_id.as_str(), text]);
        assert!(reply.status.success());
        watch.next_line(Duration::from_secs(10))
    });
    let told = Some(published.to_string());
    assert_eq!(printed, [told.clone(), told]);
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
    review_cli(&ctx, &["reply", thread_id.as_str(), "an answer"]);
    let answered = watch.next_event();
    let answer_id = ReplyId::from(answered["reply"].as_str().unwrap());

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
    let printed = ["the barrier", "and another"].map(|barrier| {
        review_cli(&ctx, &["reply", thread_id.as_str(), barrier]);
        let next = watch.next_event();
        serde_json::json!([next["event"], next["text"]])
    });
    assert_eq!(
        printed,
        [
            serde_json::json!(["reply_added", "the barrier"]),
            serde_json::json!(["reply_added", "and another"]),
        ]
    );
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
mod watch_json_streams_the_full_data_of {
    use super::*;

    #[test]
    fn a_reply() {
        let ctx = repo_with_one_file();
        let (_, published) = seed_reviews(&ctx);
        let thread_id = published_thread_id(&ctx, &published);
        let watch = WatchChild::spawn_json(&ctx);

        review_cli(&ctx, &["reply", thread_id.as_str(), "here is what I did"]);

        let event = watch.next_event();
        assert_eq!(event["event"], "reply_added");
        assert_eq!(event["review"], published.as_str());
        assert_eq!(event["thread"], thread_id.as_str());
        assert_eq!(event["channel"], "agent");
        assert_eq!(event["text"], "here is what I did");
    }

    #[test]
    fn an_addressed_thread() {
        let ctx = repo_with_one_file();
        let (_, published) = seed_reviews(&ctx);
        let thread_id = published_thread_id(&ctx, &published);
        let watch = WatchChild::spawn_json(&ctx);

        review_cli(&ctx, &["address", thread_id.as_str()]);

        let event = watch.next_event();
        assert_eq!(event["event"], "thread_state_changed");
        assert_eq!(event["thread"], thread_id.as_str());
        assert_eq!(event["from"], "open");
        assert_eq!(event["to"], "addressed");
    }

    #[test]
    fn a_new_comment() {
        let ctx = repo_with_one_file();
        let (_, published) = seed_reviews(&ctx);
        let watch = WatchChild::spawn_json(&ctx);

        add_comment(
            &ctx,
            &published,
            comment_on(
                "new comment on a line",
                on_lines(lines_of("src/deep/file.rs", 4..=9)),
            ),
            5_000,
        );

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
}
