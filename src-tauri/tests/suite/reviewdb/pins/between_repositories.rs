//! One database holds every repository, and two of them with identical trees give a
//! snapshot the same oid, so each record belongs to a repository and an oid together.

use trunk_git::commit_id::CommitId;
use trunk_review::reviewdb::pins;
use trunk_review::submission::submit;

use crate::reviewdb::fixtures::anchored_threads::{SWEEP_NOW, a_diff_thread_on};
use crate::reviewdb::fixtures::review_repo::ReviewRepo;

fn shared() -> CommitId {
    CommitId::repeating('1')
}

/// A repository and the path of a second one in the same store, each recorded as holding
/// `shared`.
fn two_repos_holding_one_oid() -> (ReviewRepo, ReviewRepo) {
    let (mine, other) = (ReviewRepo::new(), ReviewRepo::new());
    mine.store
        .write(|tx| {
            pins::mark_minted(tx, &mine.canonical, shared(), 1_000)?;
            pins::mark_minted(tx, &other.canonical, shared(), 1_000)
        })
        .unwrap();

    (mine, other)
}

#[test]
fn one_repos_pin_records_do_not_leak_into_another() {
    let (mine, other) = (ReviewRepo::new(), ReviewRepo::new());
    mine.snapshot("edited", 1_000);

    let theirs = mine
        .store
        .read(|conn| pins::reclaimable(conn, &other.canonical, SWEEP_NOW))
        .unwrap();

    assert!(theirs.is_empty(), "{theirs:?}");
}

#[test]
fn forgetting_one_repos_pin_leaves_anothers_record_alone() {
    let (mine, other) = two_repos_holding_one_oid();

    mine.forget(shared());

    let kept = mine
        .store
        .read(|conn| pins::recorded(conn, &other.canonical, shared()))
        .unwrap();
    assert!(kept);
}

/// Marked by mistake, the other repository's snapshot would be reclaimable while the
/// comment it was handed out for is still being written.
#[test]
fn anchoring_in_one_repo_does_not_mark_anothers_snapshot() {
    let (mine, other) = two_repos_holding_one_oid();

    mine.store
        .write(|tx| pins::mark_anchored(tx, &mine.canonical, shared(), 1_001))
        .unwrap();

    let inside_the_grace_window = 1_002;
    let theirs = mine
        .store
        .read(|conn| pins::reclaimable(conn, &other.canonical, inside_the_grace_window))
        .unwrap();
    assert!(theirs.is_empty(), "{theirs:?}");
}

#[test]
fn a_thread_in_one_repo_does_not_pin_another_repos_snapshot() {
    let (mine, other) = (ReviewRepo::new(), ReviewRepo::new());
    let superseded = mine.snapshot("edit 1", 1_000);
    let foreign = a_diff_thread_on(superseded);
    submit(&mine.store, &other.canonical, foreign, 1_000).unwrap();
    mine.snapshot("edit 2", 1_001);

    mine.sweep(SWEEP_NOW);

    assert!(!mine.is_pinned(superseded));
}
