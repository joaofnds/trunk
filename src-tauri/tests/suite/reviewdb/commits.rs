use trunk_git::commit_id::CommitId;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission::submit;
use trunk_review::target::Target;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{diff_anchor, member, submission};
use crate::reviewdb::fixtures::stored::only_review;

#[test]
fn seeding_a_range_populates_the_active_reviews_commits() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("x"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| {
            reviewdb::commits::seed(
                tx,
                &id,
                &[
                    member(CommitId::repeating('a'), "subject a"),
                    member(CommitId::repeating('b'), "subject b"),
                ],
            )
        })
        .unwrap();

    assert_eq!(
        store.read(|c| reviewdb::commits::list(c, &id)).unwrap(),
        vec![
            member(CommitId::repeating('a'), "subject a"),
            member(CommitId::repeating('b'), "subject b")
        ],
        "the commit set is per review and keeps its seeded order",
    );
}

#[test]
fn adding_and_removing_a_commit_is_idempotent() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, None, 0))
        .unwrap();

    store
        .write(|tx| {
            reviewdb::commits::seed(tx, &id, &[member(CommitId::repeating('a'), "subject a")])
        })
        .unwrap();
    store
        .write(|tx| {
            reviewdb::commits::seed(tx, &id, &[member(CommitId::repeating('a'), "subject a")])
        })
        .unwrap();
    assert_eq!(
        store
            .read(|c| reviewdb::commits::list(c, &id))
            .unwrap()
            .len(),
        1
    );

    store
        .write(|tx| reviewdb::commits::remove(tx, &id, CommitId::repeating('a')))
        .unwrap();
    store
        .write(|tx| reviewdb::commits::remove(tx, &id, CommitId::repeating('a')))
        .unwrap();
    assert_eq!(
        store
            .read(|c| reviewdb::commits::list(c, &id))
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn each_review_carries_its_own_commit_set() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let first = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("a"), 0))
        .unwrap();
    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("b"), 0))
        .unwrap();

    store
        .write(|tx| reviewdb::commits::seed(tx, &first, &[member(CommitId::repeating('a'), "s")]))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::commits::list(c, &second))
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn a_range_seed_keeps_hand_picked_commits() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, None, 1_000))
        .unwrap();
    store
        .write(|tx| reviewdb::commits::seed(tx, &id, &[member(CommitId::repeating('a'), "s")]))
        .unwrap();

    store
        .write(|tx| {
            reviewdb::commits::seed(
                tx,
                &id,
                &[
                    member(CommitId::repeating('a'), "s"),
                    member(CommitId::repeating('b'), "s"),
                ],
            )
        })
        .unwrap();

    assert_eq!(
        store.read(|c| reviewdb::commits::list(c, &id)).unwrap(),
        vec![
            member(CommitId::repeating('a'), "s"),
            member(CommitId::repeating('b'), "s")
        ],
        "a seed unions in: hand-picked commits survive and overlaps dedup",
    );
}

#[test]
fn a_review_lists_the_commits_its_threads_sit_on_in_the_order_they_arrived() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let note = |oid: CommitId| NewThread {
        text: "a note about the commit".to_string(),
        target: Target::Commit(oid),
        cached_excerpt: None,
        delivery: Delivery::Send,
    };
    let noted = CommitId::repeating('d');
    submit(&store, &canonical, note(noted), 1_000).unwrap();
    submit(&store, &canonical, submission("on a line"), 1_001).unwrap();
    submit(&store, &canonical, note(noted), 1_002).unwrap();
    let id = only_review(&store, &canonical).id;

    let oids = store.read(|c| reviewdb::commits::threaded(c, &id)).unwrap();

    assert_eq!(oids, vec![noted, diff_anchor().commit_oid]);
}
