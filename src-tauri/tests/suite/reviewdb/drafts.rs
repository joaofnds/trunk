use trunk_git::commit_id::CommitId;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::drafts::{self, Draft};
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{draft, submission};

#[test]
fn a_draft_saves_with_no_review_in_existence() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    drafts::autosave(&store, &canonical, &draft("half typed"), 1_000).unwrap();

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
    assert_eq!(draft.lines.start_line, 12);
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
            whole_file: true,
            ..draft("split this file")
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
fn a_draft_on_a_commit_reads_back_with_that_commit() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let on_a_commit = Draft {
        commit_oid: Some(CommitId::repeating('a')),
        ..draft("on a commit")
    };
    drafts::autosave(&store, &canonical, &on_a_commit, 1_000).unwrap();

    let draft = store
        .read(|conn| drafts::get(conn, &canonical))
        .unwrap()
        .unwrap();

    assert_eq!(draft.commit_oid, on_a_commit.commit_oid);
}

#[test]
fn a_draft_on_an_uncommitted_change_reads_back_with_no_commit() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    drafts::autosave(&store, &canonical, &draft("not committed"), 1_000).unwrap();

    let draft = store
        .read(|conn| drafts::get(conn, &canonical))
        .unwrap()
        .unwrap();

    assert_eq!(draft.commit_oid, None);
}

/// An older Trunk open on the same store refuses to read a draft whose commit is null.
#[test]
fn a_draft_on_an_uncommitted_change_stays_readable_to_an_older_trunk() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    drafts::autosave(&store, &canonical, &draft("not committed"), 1_000).unwrap();

    let stored: Option<String> = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .query_row("SELECT commit_oid FROM drafts", [], |row| row.get(0))
        .unwrap();
    assert!(stored.is_some());
}

#[test]
fn a_draft_survives_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        drafts::autosave(&store, &canonical, &draft("typing..."), 1_000).unwrap();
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
    drafts::autosave(&store, &canonical, &draft("half typed"), 1_000).unwrap();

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

    drafts::autosave(&store, &canonical, &draft("never sent"), 1_000).unwrap();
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
    drafts::autosave(&store, &canonical, &draft("half-typed line comment"), 1_000).unwrap();

    submit(
        &store,
        &canonical,
        NewThread {
            text: "a note about the commit".to_string(),
            target: Target::Commit(CommitId::repeating('d')),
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
