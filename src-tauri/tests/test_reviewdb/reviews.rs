use trunk_git::error::Code;
use trunk_lib::commands::review::rendered_threads;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::reviews::ReviewState;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::thread_state::ThreadState;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::fixtures::comments::{held, submission};
use crate::fixtures::stored::only_review;

#[test]
fn a_rename_round_trips_through_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let id = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        submit(&store, &canonical, submission("x"), 1_000).unwrap();
        let id = only_review(&store, &canonical).id;
        store
            .write(|tx| reviewdb::reviews::rename(tx, &canonical, &id, "Auth review", 0))
            .unwrap();
        id
    };

    let reopened = reviewdb::open(ctx.data_dir()).unwrap();

    assert_eq!(only_review(&reopened, &canonical).title, "Auth review");
    assert_eq!(only_review(&reopened, &canonical).id, id);
}

#[test]
fn a_default_title_carries_the_date_it_was_opened() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit(&store, &canonical, submission("x"), 1_000).unwrap();

    assert_eq!(only_review(&store, &canonical).title, "Review 1970-01-01");
}

#[test]
fn gestures_land_in_the_switched_review() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("into the first"), 1_000).unwrap();
    let first = only_review(&store, &canonical).id;

    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("second"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &second))
        .unwrap();
    submit(&store, &canonical, submission("into the second"), 1_000).unwrap();

    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &second, Channel::Human))
        .unwrap();
    assert_eq!(
        threads.len(),
        1,
        "the gesture after the switch lands in the new review"
    );
    assert_eq!(threads[0].text, "into the second");
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &first, Channel::Human))
            .unwrap()
            .len(),
        1,
        "the review switched away from keeps exactly what it had",
    );
}

#[test]
fn a_review_of_another_repo_is_not_found() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("private"), 1_000).unwrap();
    let theirs = only_review(&store, &canonical).id;
    let elsewhere = canonical.join("elsewhere");

    let refused = rendered_threads(&store, &elsewhere, Some(&theirs)).unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
}

#[test]
fn a_review_counts_its_unresolved_threads() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("open"), 1_000).unwrap();
    let addressed = submit(&store, &canonical, submission("addressed"), 1_000).unwrap();
    let done = submit(&store, &canonical, submission("done"), 1_000).unwrap();
    store
        .write(|tx| {
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &addressed,
                ThreadState::Addressed,
                Channel::Agent,
                1_001,
            )?;
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &done,
                ThreadState::Done,
                Channel::Human,
                1_001,
            )
        })
        .unwrap();

    let review = only_review(&store, &canonical);

    assert_eq!((review.unresolved_count, review.thread_count), (2, 3));
}

#[test]
fn a_held_thread_is_not_unresolved_until_it_is_sent() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, held("not sent yet"), 1_000).unwrap();

    let review = only_review(&store, &canonical);

    assert_eq!((review.unresolved_count, review.thread_count), (0, 1));
}

#[test]
fn publishing_keeps_threads_and_refs() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, held("keep me"), 1_000).unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &id, 0))
        .unwrap();

    let review = only_review(&store, &canonical);
    assert!(
        review.visible_to_agent,
        "sending hands the review to the agent"
    );
    assert_eq!(review.thread_count, 1, "publishing deletes no thread");
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
            .unwrap()[0]
            .text,
        "keep me",
    );

    let repo = ctx.repo();
    let pins: Vec<String> = repo
        .references_glob("refs/trunk/review-snapshots/*")
        .unwrap()
        .filter_map(std::result::Result::ok)
        .filter_map(|r| r.name().ok().map(str::to_owned))
        .collect();
    assert_eq!(
        pins.len(),
        1,
        "End Review no longer clears the snapshot keepalive refs — pruning is milestone 2's",
    );
}

#[test]
fn delete_review_removes_threads_and_pointer_in_one_transaction() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("doomed"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &id))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &canonical))
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
            .unwrap()
            .len(),
        0,
        "threads cascade with their review",
    );
    assert_eq!(
        store
            .read(|c| reviewdb::reviews::active(c, &canonical))
            .unwrap(),
        None,
        "the active pointer cascades too — PRAGMA foreign_keys defaults OFF, and a \
         cascade that silently does not fire leaves a dangling row",
    );
}

#[test]
fn deleting_one_review_leaves_anothers_threads_intact() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("survivor"), 1_000).unwrap();
    let keeper = only_review(&store, &canonical).id;

    let doomed = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("doomed"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &doomed))
        .unwrap();
    submit(&store, &canonical, submission("goes away"), 1_000).unwrap();

    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &doomed))
        .unwrap();

    let left = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, keeper);
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &keeper, Channel::Human))
            .unwrap()[0]
            .text,
        "survivor",
        "an operation on one review leaves the others byte-identical",
    );
}

#[test]
fn lists_every_review_for_the_repo_with_state_and_title() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // Explicit, spaced timestamps: the list orders by created_at, so a literal
    // that predates the real clock would invert the two rows.
    let first = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("First pass"), 1_000))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &first))
        .unwrap();
    submit(&store, &canonical, held("in the first"), 1_000).unwrap();
    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &first, 1_000))
        .unwrap();
    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("Second pass"), 2_000))
        .unwrap();

    let listed = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();

    assert_eq!(listed.len(), 2, "every review for the repo is listed");
    assert_eq!(listed[0].id, first);
    assert_eq!(listed[0].state, ReviewState::Open);
    assert_eq!(listed[0].thread_count, 1);
    assert_eq!(listed[1].id, second);
    assert_eq!(listed[1].state, ReviewState::Settled);
    assert_eq!(
        listed[1].title, "Second pass",
        "each row carries its own editable title and short id",
    );
}

#[test]
fn publish_leaves_the_pointer_on_the_published_review() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, held("x"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &id, 0))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::active(c, &canonical))
            .unwrap(),
        Some(id),
        "publishing does not touch the pointer — the just-published review keeps \
         receiving gestures",
    );

    submit(&store, &canonical, held("after publish"), 1_000).unwrap();
    assert_eq!(
        only_review(&store, &canonical).thread_count,
        2,
        "a published review keeps gaining threads",
    );
}

#[test]
fn reviews_keep_their_creation_order_within_one_second() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    for title in ["alpha", "beta", "gamma"] {
        store
            .write(|tx| reviewdb::reviews::create(tx, &canonical, Some(title), 1_000))
            .unwrap();
    }

    let titles: Vec<String> = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap()
        .into_iter()
        .map(|r| r.title)
        .collect();
    assert_eq!(titles, vec!["alpha", "beta", "gamma"]);
}

#[test]
fn switching_back_to_the_older_review_lists_its_threads_again() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("in the older"), 1_000).unwrap();
    let older = only_review(&store, &canonical).id;
    let newer = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("newer"), 2_000))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &newer))
        .unwrap();
    submit(&store, &canonical, submission("in the newer"), 3_000).unwrap();

    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &older))
        .unwrap();

    assert_eq!(
        rendered_threads(&store, &canonical, None)
            .unwrap()
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>(),
        vec!["in the older"],
        "the panel body and every comment badge are built from this one list, so \
         it follows the active pointer rather than the newest review",
    );
}

#[test]
fn activating_an_empty_review_hides_the_repos_other_threads() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("still in the store"), 1_000).unwrap();

    let empty = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("empty"), 2_000))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &empty))
        .unwrap();

    assert!(
        rendered_threads(&store, &canonical, None)
            .unwrap()
            .is_empty(),
        "creating a review blanks every badge in the repo until the user switches \
         back, because badges count only the active review's threads — the \
         projection milestone 5 replaces with an all-reviews unresolved count",
    );
}

#[test]
fn a_review_id_from_another_repo_is_not_found() {
    let mine = TestContext::new_empty();
    let theirs = TestContext::new_empty();
    let my_path = mine.repo_path().canonicalize().unwrap();
    let their_path = theirs.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(mine.data_dir()).unwrap();
    submit(&store, &my_path, submission("mine"), 1_000).unwrap();
    let mine_id = only_review(&store, &my_path).id;

    let err = store
        .write(|tx| reviewdb::reviews::set_active_checked(tx, &their_path, &mine_id))
        .unwrap_err();

    assert_eq!(
        err.code,
        Code::NotFound,
        "the repo a review belongs to is part of its address, not just a filter",
    );
}
