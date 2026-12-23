use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::drafts;
use trunk_review::reviewdb::drafts::Draft;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{diff_anchor, draft, submission};

#[test]
fn a_draft_saves_with_no_review_in_existence() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    drafts::autosave(
        &store,
        &canonical,
        &draft("half typed", Some(diff_anchor())),
        1_000,
    )
    .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &canonical))
            .unwrap()
            .len(),
        0,
        "the draft row has no review foreign key — autosave must strand nothing",
    );
    let draft = store
        .read(|conn| drafts::get(conn, &canonical))
        .unwrap()
        .expect("a draft was saved");
    assert_eq!(draft.text, "half typed");
    assert_eq!(draft.anchor.as_ref().unwrap().start_line, 12);
}

#[test]
fn a_whole_file_draft_reads_back_as_about_the_whole_file() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    drafts::autosave(
        &store,
        &canonical,
        &Draft {
            text: "split this file".to_string(),
            anchor: Some(diff_anchor()),
            whole_file: true,
        },
        1_000,
    )
    .unwrap();

    let draft = store
        .read(|conn| drafts::get(conn, &canonical))
        .unwrap()
        .unwrap();

    assert!(draft.whole_file);
}

#[test]
fn a_draft_survives_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        drafts::autosave(&store, &canonical, &draft("typing...", None), 1_000).unwrap();
    }

    let reopened = reviewdb::open(ctx.data_dir()).unwrap();

    assert_eq!(
        reopened
            .read(|conn| drafts::get(conn, &canonical))
            .unwrap()
            .unwrap()
            .text,
        "typing...",
        "a draft must survive a crash",
    );
}

#[test]
fn submit_creates_review_thread_and_clears_draft() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    drafts::autosave(
        &store,
        &canonical,
        &draft("half typed", Some(diff_anchor())),
        1_000,
    )
    .unwrap();

    submit(&store, &canonical, submission("finished"), 1_000).unwrap();

    let reviews = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(reviews.len(), 1, "one transaction created the review");
    assert_eq!(reviews[0].thread_count, 1, "…and the thread");
    assert!(
        store
            .read(|conn| drafts::get(conn, &canonical))
            .unwrap()
            .is_none(),
        "…and cleared the draft, so the composer never reopens with stale text",
    );
}

#[test]
fn cancelled_composer_creates_nothing() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    drafts::autosave(&store, &canonical, &draft("never sent", None), 1_000).unwrap();
    store
        .write(|tx| reviewdb::drafts::delete(tx, &canonical))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &canonical))
            .unwrap()
            .len(),
        0,
        "a cancelled composer leaves no review behind — auto-creation is at submit",
    );
    assert!(
        store
            .read(|conn| drafts::get(conn, &canonical))
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_commit_note_leaves_the_diff_composers_draft_alone() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    drafts::autosave(
        &store,
        &canonical,
        &draft("half-typed line comment", Some(diff_anchor())),
        1_000,
    )
    .unwrap();

    submit(
        &store,
        &canonical,
        NewThread {
            text: "a note about the commit".to_string(),
            target: Target::Commit("deadbeef".to_string()),
            cached_excerpt: None,
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    assert_eq!(
        store
            .read(|conn| drafts::get(conn, &canonical))
            .unwrap()
            .unwrap()
            .text,
        "half-typed line comment",
        "a commit-level note is independent of the diff composer and must not \
         discard a half-typed line comment",
    );
}
