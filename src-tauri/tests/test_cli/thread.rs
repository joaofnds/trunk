use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::{self, threads};
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::fixtures::binary::trunk_review_in;
use crate::fixtures::output::section_of;
use crate::fixtures::store::seed_reviews;
use crate::fixtures::threads::seed_anchored_thread;

#[test]
fn cli_thread_prints_the_chain_from_one_thread() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);

    let out = trunk_review_in(ctx.repo_path(), &["thread", &anchored], ctx.data_dir());

    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    for expected in [
        "a.txt:L3-L5",
        "after",
        "abc123d",
        "EXCERPT_TOKEN line",
        "please rename this",
        "**Agent reply:**",
        "REPLY_TOKEN body",
        "State: open",
        "You can: reply, address",
    ] {
        assert!(
            stdout.contains(expected),
            "the chain needs anchor, excerpt, root, attributed replies, state and actions; missing {expected:?} in {stdout:?}",
        );
    }
}

/// The `thread` verb's whole reason for existing: an agent that reads one
/// thread sees exactly the section it would have read in the document.
#[test]
fn cli_thread_markdown_matches_the_documents_section() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);
    let anchored = seed_anchored_thread(&ctx, &published);

    let one = trunk_review_in(ctx.repo_path(), &["thread", &anchored], ctx.data_dir());
    let doc = trunk_review_in(ctx.repo_path(), &["show", &published], ctx.data_dir());

    assert_eq!(
        one.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&one.stderr)
    );
    let one = String::from_utf8_lossy(&one.stdout);
    let doc = String::from_utf8_lossy(&doc.stdout);
    let section = section_of(&one);
    assert!(
        section.contains("EXCERPT_TOKEN line") && section.contains("REPLY_TOKEN body"),
        "the section must be the thread's whole content, got {section:?}",
    );
    assert!(
        doc.contains(section),
        "the thread's markdown must be the doc's section verbatim;\nsection: {section:?}\ndoc: {doc:?}",
    );
}

#[test]
fn cli_thread_answers_a_unsent_thread_exactly_as_missing() {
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

    let of_unsent = trunk_review_in(ctx.repo_path(), &["thread", &unsent_thread], ctx.data_dir());
    let of_missing = trunk_review_in(ctx.repo_path(), &["thread", "ZZZZZZZZ"], ctx.data_dir());

    assert_eq!(
        of_unsent.status.code(),
        Some(1),
        "a served verb refusing a target exits 1, not the usage code 2; stderr: {}",
        String::from_utf8_lossy(&of_unsent.stderr),
    );
    assert_eq!(of_unsent.status.code(), of_missing.status.code());
    assert_eq!(
        String::from_utf8_lossy(&of_unsent.stderr).replace(&unsent_thread, "ZZZZZZZZ"),
        String::from_utf8_lossy(&of_missing.stderr),
        "an unpublished review's thread must not leak through the thread verb",
    );
    assert!(of_unsent.stdout.is_empty(), "no partial write");
}

/// Every other markdown `thread` test seeds an anchored thread, so the other
/// two shapes reach the verb only through `--json`. A commit-level or
/// no-target thread losing its comment body would print a heading and a
/// trailer with nothing between them, and no test would notice.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn cli_thread_prints_the_comment_for_every_thread_shape() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let (_, published) = seed_reviews(&ctx);

    let (commit_level, no_target) = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let commit_level = store
            .write(|tx| {
                threads::insert(
                    tx,
                    &published,
                    threads::NewThread {
                        text: "COMMIT_LEVEL_BODY".to_string(),
                        target: Target::Commit("b918e53abcdef0123456789".to_string()),
                        cached_excerpt: None,
                        delivery: Delivery::Send,
                    },
                    960,
                )
            })
            .unwrap();
        let no_target = store
            .write(|tx| {
                threads::insert(
                    tx,
                    &published,
                    threads::NewThread {
                        text: "NO_TARGET_BODY".to_string(),
                        target: Target::None,
                        cached_excerpt: None,
                        delivery: Delivery::Send,
                    },
                    970,
                )
            })
            .unwrap();
        (commit_level, no_target)
    };

    for (id, body) in [
        (&commit_level, "COMMIT_LEVEL_BODY"),
        (&no_target, "NO_TARGET_BODY"),
    ] {
        let out = trunk_review_in(ctx.repo_path(), &["thread", id], ctx.data_dir());
        let stdout = String::from_utf8_lossy(&out.stdout);
        let section = section_of(&stdout);

        assert!(
            section.contains("**Reviewer:**") && section.contains(body),
            "the section for {id} must carry its comment, got {section:?}",
        );
    }
}
