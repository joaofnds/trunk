use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::doc::{CheckoutPaths, ReviewDoc, Shown, render_review_doc};
use trunk_review::reviewdb;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::{Scope, Target};

use crate::common::context::TestContext;
use crate::fixtures::comments::{diff_anchor, held, submission};
use crate::fixtures::stored::only_review;

/// The document the panel copies while it shows the threads `shown` names.
fn panel_doc(
    ctx: &TestContext,
    store: &reviewdb::Store,
    review_id: &str,
    shown: &[String],
) -> Result<String, TrunkError> {
    let doc = ReviewDoc {
        review_id,
        reader: Channel::Human,
        shown: Shown::Only(shown),
    };

    render_review_doc(
        store,
        &ctx.repo_path().canonicalize().unwrap(),
        &doc,
        &CheckoutPaths::of(&ctx.repo()),
        &Environment::default(),
    )
}

fn every_thread(store: &Store, review_id: &str) -> Vec<String> {
    store
        .read(|c| reviewdb::threads::list_for_review(c, review_id, Channel::Human))
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect()
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn renders_a_stored_review() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbeta\ngamma\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let head = ctx
        .repo()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    for (text, excerpt) in [("first note", "alpha"), ("second note", "beta")] {
        let mut anchor = diff_anchor();
        anchor.commit_oid = head.clone();
        anchor.file_path = "a.txt".to_string();
        anchor.start_line = 1;
        anchor.end_line = 1;
        submit(
            &store,
            &canonical,
            NewThread {
                text: text.to_string(),
                target: Target::Diff {
                    anchor,
                    scope: Scope::Lines,
                },
                cached_excerpt: Some(excerpt.to_string()),
                delivery: Delivery::Hold,
            },
            1_000,
        )
        .unwrap();
    }
    let review = only_review(&store, &canonical);
    store
        .write(|tx| reviewdb::commits::add(tx, &review.id, &head, "head subject"))
        .unwrap();

    let doc = panel_doc(&ctx, &store, &review.id, &every_thread(&store, &review.id)).unwrap();

    assert!(
        doc.contains("first note"),
        "both thread bodies must reach the doc"
    );
    assert!(
        !doc.contains("review reply"),
        "an unsent review's doc must omit the CLI instructions (criterion 11)",
    );
    assert!(doc.contains("second note"));
    assert!(
        doc.contains(&review.id),
        "the doc must name the review's short id — it is how the CLI addresses it",
    );
    assert!(
        doc.contains("## Commits"),
        "the commit set still feeds the Commits section"
    );
}

#[test]
fn a_sent_reviews_doc_teaches_the_generating_binarys_own_path_and_verbs() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("sent note"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    let doc = panel_doc(&ctx, &store, &id, &every_thread(&store, &id)).unwrap();

    let exe = std::env::current_exe().unwrap().display().to_string();
    assert!(doc.contains(&format!("{exe} review reply")));
}

#[test]
fn an_archived_reviews_doc_omits_the_cli_the_agent_cannot_use_on_it() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("sent note"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;
    store
        .write(|tx| reviewdb::reviews::archive(tx, &canonical, &id, 2_000))
        .unwrap();

    let doc = panel_doc(&ctx, &store, &id, &every_thread(&store, &id)).unwrap();

    assert!(doc.contains("sent note"));
    assert!(
        !doc.contains("review reply"),
        "the CLI answers an archived review's ids as missing, so its doc must not teach it",
    );
}

#[test]
fn a_review_with_no_threads_refuses_to_render() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, None, 0))
        .unwrap();

    let err = panel_doc(&ctx, &store, &id, &every_thread(&store, &id)).unwrap_err();

    assert_eq!(err.code, Code::NoThreads);
}

#[test]
fn a_doc_holds_only_the_threads_the_panel_shows() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let shown = submit(&store, &canonical, submission("shown note"), 1_000).unwrap();
    submit(&store, &canonical, submission("filtered note"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    let doc = panel_doc(&ctx, &store, &id, &[shown]).unwrap();

    assert!(doc.contains("shown note"));
    assert!(!doc.contains("filtered note"), "got: {doc}");
}

#[test]
fn a_doc_with_none_of_its_threads_shown_refuses_to_render() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("filtered note"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    let err = panel_doc(&ctx, &store, &id, &[]).unwrap_err();

    assert_eq!(err.code, Code::NoThreads);
}

#[test]
fn mutating_one_review_leaves_another_doc_byte_identical() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, held("in the first"), 1_000).unwrap();
    let first = only_review(&store, &canonical).id;
    let before = panel_doc(&ctx, &store, &first, &every_thread(&store, &first)).unwrap();

    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("other"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &second))
        .unwrap();
    submit(&store, &canonical, held("in the second"), 1_000).unwrap();
    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &second, 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::rename(tx, &canonical, &second, "renamed", 0))
        .unwrap();

    assert_eq!(
        panel_doc(&ctx, &store, &first, &every_thread(&store, &first)).unwrap(),
        before,
        "any operation on one review must leave the others' printed content unchanged",
    );
}
