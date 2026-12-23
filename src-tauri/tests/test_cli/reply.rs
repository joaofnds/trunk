use std::process::{Command, Stdio};
use std::time::Duration;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::fixtures::binary::{trunk_review_in, wait_or_kill};
use crate::fixtures::store::{published_thread_id, seed_reviews};

#[test]
fn cli_reply_posts_an_agent_attributed_reply() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let out = trunk_review_in(
        ctx.repo_path(),
        &["reply", &thread_id, "done, see the new commit"],
        ctx.data_dir(),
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
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let mut child = Command::new(env!("CARGO_BIN_EXE_trunk"))
        .args(["review", "reply", &thread_id, "--stdin"])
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
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);

    let spawn = |text: &str| {
        Command::new(env!("CARGO_BIN_EXE_trunk"))
            .args(["review", "reply", &thread_id, text])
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
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (unsent, _) = seed_reviews(&ctx);
    let unsent_thread = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        store
            .write(|tx| {
                threads::insert(
                    tx,
                    &unsent,
                    threads::NewThread {
                        text: "unpublished".to_string(),
                        target: Target::None,
                        cached_excerpt: None,
                        delivery: Delivery::Hold,
                    },
                    600,
                )
            })
            .unwrap()
    };

    let of_unsent = trunk_review_in(
        ctx.repo_path(),
        &["reply", &unsent_thread, "hello"],
        ctx.data_dir(),
    );
    let of_missing = trunk_review_in(
        ctx.repo_path(),
        &["reply", "ZZZZZZZZ", "hello"],
        ctx.data_dir(),
    );

    assert_ne!(of_unsent.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&of_unsent.stderr).replace(&unsent_thread, "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
        "an unpublished review must not leak through reply either",
    );
}
