use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::reviewdb::{self, reviews};

use crate::cli::fixtures::binary::review_cli;
use crate::cli::fixtures::comments::{add_comment, comment};
use crate::cli::fixtures::store::{published_thread_id, seed_reviews};
use crate::cli::fixtures::watch_child::WatchChild;
use crate::common::context::TestContext;

/// Hold a comment in `review`'s batch, as the app's "Add to batch" does.
fn hold_thread(ctx: &TestContext, review: &ReviewId, text: &str) -> ThreadId {
    let held = NewThread {
        delivery: Delivery::Hold,
        ..comment(text)
    };
    add_comment(ctx, review, held, 600)
}

fn hold_reply(ctx: &TestContext, thread_id: &ThreadId, text: &str) {
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| {
            trunk_review::reviewdb::replies::add(
                tx,
                &canonical,
                thread_id,
                text,
                Channel::Human,
                Delivery::Hold,
                700,
            )
        })
        .unwrap();
}

#[test]
fn cli_list_counts_only_the_threads_the_agent_was_sent() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    hold_thread(&ctx, &published, "not sent yet");

    let out = review_cli(&ctx, &["list"]);

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("(1 thread)"),
        "a held thread must not show in the count, got {stdout:?}",
    );
}

#[test]
fn cli_thread_on_a_held_comment_answers_as_missing() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let held = hold_thread(&ctx, &published, "not sent yet");

    let of_held = review_cli(&ctx, &["thread", held.as_str()]);
    let of_missing = review_cli(&ctx, &["thread", "ZZZZZZZZ"]);

    assert_ne!(of_held.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&of_held.stderr).replace(held.as_str(), "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
    );
}

#[test]
fn cli_threads_leaves_out_a_held_thread() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let held = hold_thread(&ctx, &published, "HELD_THREAD_BODY");

    let out = review_cli(&ctx, &["threads", published.as_str()]);

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("a note"), "{stdout}");
    assert!(!stdout.contains(held.as_str()) && !stdout.contains("HELD_THREAD_BODY"));
}

#[test]
fn cli_thread_leaves_out_a_held_reply() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    hold_reply(&ctx, &thread_id, "HELD_REPLY_BODY");

    let out = review_cli(&ctx, &["thread", thread_id.as_str()]);

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("a note"), "{stdout}");
    assert!(!stdout.contains("HELD_REPLY_BODY"));
}

#[test]
fn cli_show_leaves_out_a_held_reply() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    hold_reply(&ctx, &thread_id, "HELD_REPLY_BODY");

    let out = review_cli(&ctx, &["show", published.as_str()]);

    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stdout).contains("HELD_REPLY_BODY"));
}

#[test]
fn watch_json_reports_a_review_added_when_its_first_thread_is_sent() {
    let ctx = TestContext::new_empty();
    let (unsent, _) = seed_reviews(&ctx);
    let watch = WatchChild::spawn_json(&ctx);

    let thread = add_comment(&ctx, &unsent, comment("first word"), 900);
    let added = watch.next_event();
    let content = watch.next_event();

    assert_eq!(
        added,
        serde_json::json!({
            "event": "review_added",
            "review": unsent,
            "title": "draft in progress",
            "state": "open",
        }),
    );
    assert_eq!(content["event"], "thread_added", "{content}");
    assert_eq!(content["thread"], thread.as_str());
}

#[test]
fn watch_json_reports_a_held_comment_only_once_its_batch_is_sent() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    let watch = WatchChild::spawn_json(&ctx);

    let held = hold_thread(&ctx, &published, "not sent yet");
    let barrier = review_cli(&ctx, &["reply", thread_id.as_str(), "seen"]);
    let while_held = watch.next_event();
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| reviews::send_batch(tx, &canonical, &published, 800))
        .unwrap();
    let sent = watch.next_event();

    assert!(barrier.status.success());
    assert_eq!(while_held["event"], "reply_added", "{while_held}");
    assert_eq!(sent["event"], "thread_added", "{sent}");
    assert_eq!(sent["thread"], held.as_str());
}
