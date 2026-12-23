use crate::cli::fixtures::binary::review_cli;
use crate::cli::fixtures::comments::{add_comment, comment};
use crate::cli::fixtures::store::{archive, published_thread_id, repo_with_one_file, seed_reviews};
use crate::common::context::TestContext;
use trunk_review::reviewdb::ids::ReviewId;

/// Send a thread into `review`, which hands it to the agent.
fn send_thread(ctx: &TestContext, review: &ReviewId) {
    add_comment(ctx, review, comment("sent"), 400);
}

fn refuses_to_write_to_an_archived_reviews_thread(verb: &[&str]) {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    archive(&ctx, &published);
    let [verb, rest @ ..] = verb else {
        unreachable!("each case names its verb")
    };

    let refused = review_cli(&ctx, &[&[*verb, thread_id.as_str()], rest].concat());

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
    let ctx = repo_with_one_file();
    let (other, published) = seed_reviews(&ctx);
    send_thread(&ctx, &other);
    archive(&ctx, &published);

    let out = review_cli(&ctx, &["list"]);

    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains(other.as_str()) && !stdout.contains(published.as_str()),
        "only the archived review is put away from the agent, got {stdout:?}",
    );
}

#[test]
fn cli_answers_an_archived_review_exactly_as_missing() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    archive(&ctx, &published);

    let of_archived = review_cli(&ctx, &["show", published.as_str()]);
    let of_missing = review_cli(&ctx, &["show", "ZZZZZZZZ"]);

    assert_ne!(of_archived.status.code(), Some(0));
    assert_eq!(of_archived.status.code(), of_missing.status.code());
    assert_eq!(
        String::from_utf8_lossy(&of_archived.stderr).replace(published.as_str(), "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
    );
}

#[test]
fn cli_answers_an_archived_reviews_thread_exactly_as_missing() {
    let ctx = TestContext::new_empty();
    let (_, published) = seed_reviews(&ctx);
    let thread_id = published_thread_id(&ctx, &published);
    archive(&ctx, &published);

    let of_archived = review_cli(&ctx, &["thread", thread_id.as_str()]);
    let of_missing = review_cli(&ctx, &["thread", "ZZZZZZZZ"]);

    assert_ne!(of_archived.status.code(), Some(0));
    assert_eq!(of_archived.status.code(), of_missing.status.code());
    assert_eq!(
        String::from_utf8_lossy(&of_archived.stderr).replace(thread_id.as_str(), "ZZZZZZZZ"),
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
