use std::process::{Command, Stdio};
use std::time::Duration;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::threads::NewThread;

use crate::cli::fixtures::binary::{review_cli, wait_or_kill};
use crate::cli::fixtures::comments::{add_comment, comment};
use crate::cli::fixtures::store::{published_thread_id, repo_with_one_file, seed_reviews};

#[test]
fn cli_reply_posts_an_agent_attributed_reply() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let out = review_cli(
        &ctx,
        &["reply", thread_id.as_str(), "done, see the new commit"],
    );

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let replies = store
        .read(|c| {
            trunk_review::reviewdb::replies::list_for_threads(c, &[thread_id], Channel::Human)
        })
        .unwrap();
    let reply = replies
        .values()
        .flatten()
        .next()
        .expect("the reply must land in the store");
    assert_eq!(reply.text, "done, see the new commit");
    assert_eq!(
        reply.channel,
        trunk_review::channel::Channel::Agent,
        "a CLI write renders as agent, whoever drove it",
    );
}

#[test]
fn cli_reply_reads_the_text_from_stdin() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let mut child = Command::new(env!("CARGO_BIN_EXE_trunk"))
        .args(["review", "reply", thread_id.as_str(), "--stdin"])
        .current_dir(ctx.repo_path())
        .env("TRUNK_DATA_DIR", ctx.data_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"multi\nline\nreply")
            .unwrap();
    }
    let out = wait_or_kill(child, Duration::from_secs(10));

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let replies = store
        .read(|c| {
            trunk_review::reviewdb::replies::list_for_threads(c, &[thread_id], Channel::Human)
        })
        .unwrap();
    assert_eq!(
        replies.values().flatten().next().unwrap().text,
        "multi\nline\nreply",
    );
}

#[test]
fn two_concurrent_cli_replies_both_land() {
    let ctx = repo_with_one_file();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let spawn = |text: &str| {
        Command::new(env!("CARGO_BIN_EXE_trunk"))
            .args(["review", "reply", thread_id.as_str(), text])
            .current_dir(ctx.repo_path())
            .env("TRUNK_DATA_DIR", ctx.data_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = spawn("first writer");
    let second = spawn("second writer");

    let first = wait_or_kill(first, Duration::from_secs(10));
    let second = wait_or_kill(second, Duration::from_secs(10));

    assert!(
        first.status.success() && second.status.success(),
        "busy_timeout must turn contention into queueing; stderr: {} / {}",
        String::from_utf8_lossy(&first.stderr),
        String::from_utf8_lossy(&second.stderr),
    );
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let replies = store
        .read(|c| {
            trunk_review::reviewdb::replies::list_for_threads(c, &[thread_id], Channel::Human)
        })
        .unwrap();
    assert_eq!(
        replies.values().flatten().count(),
        2,
        "both concurrent writes must land",
    );
}

#[test]
fn cli_reply_to_a_unsent_thread_answers_as_missing() {
    let ctx = repo_with_one_file();
    let (unsent, _) = seed_reviews(&ctx);
    let unsent_thread = add_comment(
        &ctx,
        &unsent,
        NewThread {
            delivery: Delivery::Hold,
            ..comment("unpublished")
        },
        600,
    );

    let of_unsent = review_cli(&ctx, &["reply", unsent_thread.as_str(), "hello"]);
    let of_missing = review_cli(&ctx, &["reply", "ZZZZZZZZ", "hello"]);

    assert_ne!(of_unsent.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&of_unsent.stderr).replace(unsent_thread.as_str(), "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
        "an unpublished review must not leak through reply either",
    );
}
