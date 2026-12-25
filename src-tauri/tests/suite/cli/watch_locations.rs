use trunk_git::commit_id::CommitId;
use trunk_review::target::Target;

use crate::cli::fixtures::comments::{add_comment, comment, comment_on};
use crate::cli::fixtures::store::{repo_with_one_file, seed_reviews};
use crate::cli::fixtures::threads::{seed_current_file_thread, seed_whole_file_thread};
use crate::cli::fixtures::watch_child::WatchChild;
use crate::common::context::TestContext;

#[test]
fn watch_json_locates_a_current_file_thread_by_its_content_pin() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let watch = WatchChild::spawn_json(&ctx);

    seed_current_file_thread(&ctx, &published);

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
fn watch_json_names_only_the_commit_on_a_commit_level_thread() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let watch = WatchChild::spawn_json(&ctx);

    let thread = add_comment(
        &ctx,
        &published,
        comment_on(
            "about the whole commit",
            Target::Commit(CommitId::repeating('c')),
        ),
        600,
    );

    assert_eq!(
        watch.next_event(),
        serde_json::json!({
            "event": "thread_added",
            "review": published,
            "thread": thread,
            "state": "open",
            "text": "about the whole commit",
            "commit_oid": CommitId::repeating('c'),
        }),
    );
}

#[test]
fn watch_json_names_no_location_on_a_target_less_thread() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let watch = WatchChild::spawn_json(&ctx);

    let thread = add_comment(
        &ctx,
        &published,
        comment("about nothing in particular"),
        600,
    );

    assert_eq!(
        watch.next_event(),
        serde_json::json!({
            "event": "thread_added",
            "review": published,
            "thread": thread,
            "state": "open",
            "text": "about nothing in particular",
        }),
    );
}
