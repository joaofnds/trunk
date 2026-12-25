use trunk_git::commit_id::CommitId;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::{Scope, Target};

use crate::cli::fixtures::binary::review_cli;
use crate::cli::fixtures::store::seed_reviews;
use crate::cli::fixtures::threads::seed_whole_file_thread;
use crate::common::context::TestContext;

/// A whole-file thread on a commit, the shape Comment File makes outside the
/// current-file view: located by its anchor, with no pin.
fn seed_anchored_whole_file_thread(ctx: &TestContext, review: &ReviewId) -> ThreadId {
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    store
        .write(|tx| {
            threads::insert(
                tx,
                review,
                threads::NewThread {
                    text: "split this file up".to_string(),
                    target: Target::Diff {
                        anchor: trunk_review::anchor::Anchor {
                            commit_oid: CommitId::repeating('a'),
                            lines: trunk_review::anchor::FileLines {
                                file_path: "a.txt".to_string(),
                                source: trunk_review::anchor::Source::FullFile,
                                side: trunk_review::anchor::Side::New,
                                start_line: 1,
                                end_line: 3,
                            },
                        },
                        scope: Scope::WholeFile,
                    },
                    cached_excerpt: Some("EXCERPT_TOKEN".to_string()),
                    delivery: Delivery::Send,
                },
                500,
            )
        })
        .unwrap()
}

#[test]
fn cli_threads_locates_a_whole_file_thread_by_its_file_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    seed_whole_file_thread(&ctx, &published);

    let out = review_cli(&ctx, &["threads", published.as_str()]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("a.txt (whole file)"), "{stdout}");
    assert!(!stdout.contains("a.txt:1-3"), "{stdout}");
}

/// The pin's block is the whole file, which the comment is about rather than
/// quoting, so the line names the file and leaves its text out.
#[test]
fn cli_threads_json_marks_a_whole_file_thread_and_leaves_out_the_file() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = seed_whole_file_thread(&ctx, &published);

    let out = review_cli(&ctx, &["threads", published.as_str(), "--json"]);

    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("one object per line"))
        .find(|v| v["thread"] == thread_id.as_str())
        .expect("the whole-file thread is listed");
    assert_eq!(
        line,
        serde_json::json!({
            "review": published,
            "thread": thread_id,
            "state": "open",
            "stale": false,
            "text": "split this file up",
            "content_pin": { "file_path": "a.txt", "start_line": 1, "end_line": 3 },
            "whole_file": true,
        }),
    );
}

/// The agent is told which file the comment is about and is never shown the
/// file: it can read the file itself, and a whole file printed into the
/// thread buries the comment.
#[test]
fn cli_thread_on_a_whole_file_thread_names_the_file_and_prints_no_code() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = seed_whole_file_thread(&ctx, &published);

    let out = review_cli(&ctx, &["thread", thread_id.as_str()]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("a.txt (whole file, current file)"),
        "{stdout}"
    );
    assert!(!stdout.contains("L1-L3"), "{stdout}");
    assert!(!stdout.contains("two"), "{stdout}");
    assert!(!stdout.contains("No excerpt was captured"), "{stdout}");
}

#[test]
fn cli_threads_locates_a_whole_file_thread_on_a_commit_by_its_file_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    seed_anchored_whole_file_thread(&ctx, &published);

    let out = review_cli(&ctx, &["threads", published.as_str()]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("a.txt (whole file)"), "{stdout}");
    assert!(!stdout.contains("a.txt:1-3"), "{stdout}");
}

#[test]
fn cli_thread_on_a_whole_file_thread_on_a_commit_names_the_file_and_prints_no_code() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = seed_anchored_whole_file_thread(&ctx, &published);

    let out = review_cli(&ctx, &["thread", thread_id.as_str()]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("a.txt (whole file, aaaaaaa"), "{stdout}");
    assert!(!stdout.contains("L1-L3"), "{stdout}");
    assert!(!stdout.contains("EXCERPT_TOKEN"), "{stdout}");
    assert!(!stdout.contains("No excerpt was captured"), "{stdout}");
}
