use trunk_git::commit_id::CommitId;
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};
use trunk_review::anchor::{Anchor, FileLines};
use trunk_review::channel::Channel;
use trunk_review::doc::{CheckoutPaths, ReviewDoc, Shown, render_review_doc};
use trunk_review::reviewdb;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{diff_anchor, held, member, on_lines, submission};
use crate::reviewdb::fixtures::review_repo::ReviewRepo;
use crate::reviewdb::fixtures::stored::only_review;

/// The document the panel copies while it shows the threads `shown` names.
fn panel_doc(
    ctx: &TestContext,
    store: &reviewdb::Store,
    review_id: &ReviewId,
    shown: &[ThreadId],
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

fn every_thread(store: &Store, review_id: &ReviewId) -> Vec<ThreadId> {
    store
        .read(|c| reviewdb::threads::list_for_review(c, review_id, Channel::Human))
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect()
}

mod of_a_review_the_agent_was_not_sent {
    use super::*;

    /// The document of an unsent review holding two notes and the commit they are on.
    fn rendered(head: CommitId, ctx: &TestContext) -> (ReviewId, String) {
        let canonical = ctx.repo_path().canonicalize().unwrap();
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        submit(&store, &canonical, note("first note", head), 1_000).unwrap();
        submit(&store, &canonical, note("second note", head), 1_000).unwrap();
        let review = only_review(&store, &canonical).id;
        store
            .write(|tx| reviewdb::commits::seed(tx, &review, &[member(head, "head subject")]))
            .unwrap();

        let doc = panel_doc(ctx, &store, &review, &every_thread(&store, &review)).unwrap();
        (review, doc)
    }

    fn note(text: &str, commit_oid: CommitId) -> NewThread {
        let anchor = Anchor {
            commit_oid,
            lines: FileLines {
                file_path: "a.txt".to_string(),
                start_line: 1,
                end_line: 1,
                ..diff_anchor().lines
            },
        };
        NewThread {
            target: on_lines(anchor),
            ..held(text)
        }
    }

    fn repo_with_a_commit() -> (TestContext, CommitId) {
        let ctx = TestContext::builder()
            .with_file("a.txt", "alpha\nbeta\ngamma\n")
            .with_commit("c1")
            .build();
        let head = ctx.repo().head().unwrap().target().unwrap().into();
        (ctx, head)
    }

    #[test]
    fn prints_the_id_the_notes_and_the_commits() {
        let (ctx, head) = repo_with_a_commit();

        let (review, doc) = rendered(head, &ctx);

        assert!(doc.contains(review.as_str()), "{doc}");
        assert!(doc.contains("first note"), "{doc}");
        assert!(doc.contains("second note"), "{doc}");
        assert!(doc.contains("## Commits"), "{doc}");
    }

    #[test]
    fn leaves_out_the_agents_instructions() {
        let (ctx, head) = repo_with_a_commit();

        let (_, doc) = rendered(head, &ctx);

        assert!(!doc.contains("review reply"), "{doc}");
    }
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
        .write(|tx| reviewdb::reviews::create(tx, &canonical, 0))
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
        .write(|tx| reviewdb::reviews::create(tx, &canonical, 0))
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

mod names_the_commit_a_note_is_on {
    use super::*;

    /// The heading of a note on `commit`, once the working tree has changed since.
    fn heading_of_a_note_on(repo: &ReviewRepo, commit: CommitId) -> String {
        let note = NewThread {
            target: Target::Commit(commit),
            ..submission("a note")
        };
        let shown = [submit(&repo.store, &repo.canonical, note, 1_000).unwrap()];
        repo.snapshot("changed since", 2_000);
        let review = only_review(&repo.store, &repo.canonical).id;

        let doc = panel_doc(&repo.ctx, &repo.store, &review, &shown).unwrap();

        doc.lines()
            .find(|line| line.starts_with("### ["))
            .unwrap()
            .replace(shown[0].as_str(), "id")
    }

    #[test]
    fn by_its_hash_alone_when_nobody_added_it_to_the_review() {
        let repo = ReviewRepo::new();
        let head = repo.ctx.repo().head().unwrap().target().unwrap().into();

        assert_eq!(
            heading_of_a_note_on(&repo, head),
            format!("### [id] {}: open", head.short())
        );
    }

    #[test]
    fn as_uncommitted_changes_when_it_is_a_snapshot() {
        let repo = ReviewRepo::new();
        let snapshot = repo.snapshot("two", 1_000);

        assert_eq!(
            heading_of_a_note_on(&repo, snapshot),
            format!(
                "### [id] {} -- (uncommitted changes, not a real commit): open",
                snapshot.short()
            )
        );
    }
}
