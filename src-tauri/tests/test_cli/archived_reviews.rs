use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::fixtures::binary::trunk_review_in;
use crate::fixtures::store::{archive, published_thread_id, seed_reviews};

/// Send a thread into `review`, which hands it to the agent.
fn send_thread(ctx: &TestContext, review: &str) {
    reviewdb::open(ctx.data_dir())
        .unwrap()
        .write(|tx| {
            threads::insert(
                tx,
                review,
                threads::NewThread {
                    text: "sent".to_string(),
                    target: Target::None,
                    cached_excerpt: None,
                    delivery: Delivery::Send,
                },
                400,
            )
        })
        .unwrap();
}

fn refuses_to_write_to_an_archived_reviews_thread(verb: &[&str]) {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    archive(&ctx, &published);
    let [verb, rest @ ..] = verb else {
        unreachable!("each case names its verb")
    };

    let refused = trunk_review_in(
        ctx.repo_path(),
        &[&[*verb, &thread_id], rest].concat(),
        ctx.data_dir(),
    );

    assert_ne!(refused.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&refused.stderr)
            .contains(&format!("no thread with id {thread_id}")),
        "{}",
        String::from_utf8_lossy(&refused.stderr),
    );
}

#[test]
fn cli_list_leaves_out_an_archived_review() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (other, published) = seed_reviews(&ctx);
    send_thread(&ctx, &other);
    archive(&ctx, &published);

    let out = trunk_review_in(ctx.repo_path(), &["list"], ctx.data_dir());

    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(&other) && !stdout.contains(&published),
        "only the archived review is put away from the agent, got {stdout:?}",
    );
}

#[test]
fn cli_answers_an_archived_review_exactly_as_missing() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    archive(&ctx, &published);

    let of_archived = trunk_review_in(ctx.repo_path(), &["show", &published], ctx.data_dir());
    let of_missing = trunk_review_in(ctx.repo_path(), &["show", "ZZZZZZZZ"], ctx.data_dir());

    assert_ne!(of_archived.status.code(), Some(0));
    assert_eq!(of_archived.status.code(), of_missing.status.code());
    assert_eq!(
        String::from_utf8_lossy(&of_archived.stderr).replace(&published, "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
    );
}

#[test]
fn cli_answers_an_archived_reviews_thread_exactly_as_missing() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    archive(&ctx, &published);

    let of_archived = trunk_review_in(ctx.repo_path(), &["thread", &thread_id], ctx.data_dir());
    let of_missing = trunk_review_in(ctx.repo_path(), &["thread", "ZZZZZZZZ"], ctx.data_dir());

    assert_ne!(of_archived.status.code(), Some(0));
    assert_eq!(of_archived.status.code(), of_missing.status.code());
    assert_eq!(
        String::from_utf8_lossy(&of_archived.stderr).replace(&thread_id, "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
    );
}

#[test]
fn cli_refuses_a_reply_to_an_archived_reviews_thread() {
    refuses_to_write_to_an_archived_reviews_thread(&["reply", "too late"]);
}

#[test]
fn cli_refuses_to_address_an_archived_reviews_thread() {
    refuses_to_write_to_an_archived_reviews_thread(&["address"]);
}
