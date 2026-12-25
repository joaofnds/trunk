use crate::common::rendered_threads::rendered_threads;
use trunk_review::anchor::{Side, Source};
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::reviews::ReviewState;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::{Scope, Target};

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{diff_anchor, full_file_submission, submission};
use crate::reviewdb::fixtures::stored::only_review;

#[test]
fn submit_with_no_active_review_creates_one() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit(&store, &canonical, submission("looks wrong"), 1_000).unwrap();

    let reviews = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(
        reviews.len(),
        1,
        "a gesture with no active review creates one"
    );
    assert_eq!(
        reviews[0].state,
        ReviewState::Open,
        "the comment that created the review went live with it",
    );
    assert_eq!(reviews[0].thread_count, 1);
}

#[test]
fn a_submitted_thread_survives_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        submit(&store, &canonical, submission("still here?"), 1_000).unwrap();
    }

    let reopened = reviewdb::open(ctx.data_dir()).unwrap();

    let reviews = reopened
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(reviews.len(), 1);
    let threads = reopened
        .read(|c| reviewdb::threads::list_for_review(c, &reviews[0].id, Channel::Human))
        .unwrap();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].text, "still here?");
    assert_eq!(
        threads[0].target.anchor().unwrap().lines.start_line,
        12,
        "the anchor must round-trip through the store, not just the body",
    );
}

#[test]
fn a_listed_thread_carries_the_time_it_was_submitted() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("when was this?"), 1_234).unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert_eq!(
        threads[0].created_at, 1_234,
        "the card shows how long ago the root comment was written",
    );
}

#[test]
fn a_whole_file_thread_reads_back_as_about_the_whole_file() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let whole = full_file_submission("a\nb\nc", 1, 3, Scope::WholeFile);
    submit(&store, &canonical, whole, 1_000).unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert!(threads[0].whole_file);
}

#[test]
fn a_line_range_thread_reads_back_as_about_its_lines() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &store,
        &canonical,
        full_file_submission("a\nb\nc", 1, 3, Scope::Lines),
        1_000,
    )
    .unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert!(!threads[0].whole_file);
}

#[test]
fn a_second_submit_lands_in_the_same_review() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit(&store, &canonical, submission("first"), 1_000).unwrap();
    submit(&store, &canonical, submission("second"), 1_000).unwrap();

    let reviews = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(
        reviews.len(),
        1,
        "auto-creation fires only when there is no active review",
    );
    assert_eq!(reviews[0].thread_count, 2);
}

#[test]
fn one_repos_threads_do_not_leak_into_another() {
    let ctx = TestContext::new_empty();
    let other = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit(&store, &canonical, submission("mine"), 1_000).unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &other_canonical))
            .unwrap()
            .len(),
        0,
        "one database holds every repo, so the repo_path column is the isolation",
    );
}

#[test]
fn a_named_review_lists_its_threads_while_another_is_active() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("in the first"), 1_000).unwrap();
    let first = only_review(&store, &canonical).id;
    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("second"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &second))
        .unwrap();

    let threads = rendered_threads(&store, &canonical, Some(&first)).unwrap();

    let texts: Vec<&str> = threads.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, ["in the first"]);
}

#[test]
fn a_thread_anchor_round_trips_every_field() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let mut anchor = diff_anchor();
    anchor.lines.source = Source::FullFile;
    anchor.lines.side = Side::Old;

    submit(
        &store,
        &canonical,
        NewThread {
            text: "whole-file note".to_string(),
            target: Target::Diff {
                anchor: anchor.clone(),
                scope: Scope::Lines,
            },
            cached_excerpt: Some("x".to_string()),
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let id = only_review(&store, &canonical).id;
    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
        .unwrap();
    // Anchor derives no PartialEq, so compare the whole shape rather than the
    // one field a partial assertion would happen to cover.
    assert_eq!(
        serde_json::to_value(threads[0].target.anchor().unwrap()).unwrap(),
        serde_json::to_value(&anchor).unwrap(),
    );
}

#[test]
fn threads_keep_their_insertion_order_within_one_second() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // The same pinned timestamp for all three: ordering must not fall through to
    // the random id, which would sort them by a coin flip.
    for text in ["first", "second", "third"] {
        submit(&store, &canonical, submission(text), 1_000).unwrap();
    }

    let id = only_review(&store, &canonical).id;
    let texts: Vec<String> = store
        .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
        .unwrap()
        .into_iter()
        .map(|t| t.text)
        .collect();
    assert_eq!(texts, vec!["first", "second", "third"]);
}

#[test]
fn a_repo_with_no_active_review_lists_no_threads_without_erroring() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let threads = rendered_threads(&store, &canonical, None).unwrap();

    assert!(
        threads.is_empty(),
        "a repo with no review has no threads to show — an empty list, never an \
         error, which is what the panel's read path depends on",
    );
}
