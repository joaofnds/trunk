use trunk_git::error::Code;

use crate::reviewdb::stale;
use crate::reviewdb::tests::fixtures::anchored_threads::{
    SWEEP_NOW, a_thread_on_a_workdir_snapshot,
};
use crate::reviewdb::tests::fixtures::objects;
use crate::snapshot::keep_snapshot_ref;
use crate::test_review::ReviewRepo;

#[test]
fn a_thread_on_a_commit_stays_fresh_however_far_the_working_tree_moves() {
    let repo = ReviewRepo::new();
    repo.comment_on(repo.context.id_of("HEAD"), 1_000);
    repo.snapshot("edited", 2_000);

    repo.recompute_stale();

    assert!(!repo.only_thread().stale);
}

#[test]
fn a_thread_on_a_commit_claiming_the_snapshot_author_stays_fresh() {
    let repo = ReviewRepo::new();
    let impostor = objects::a_commit_impersonating_a_snapshot(&repo.context);
    repo.comment_on(impostor, 1_000);

    repo.recompute_stale();

    assert!(!repo.only_thread().stale);
}

/// A ref can land in the keepalive namespace without Trunk minting anything: a
/// mirror clone or a `+refs/*:refs/*` fetch puts one there, and the sweep adopts
/// every ref it finds. Adopting a pin must not make its commit a snapshot.
#[test]
fn a_thread_on_a_commit_someone_else_kept_alive_stays_fresh() {
    let repo = ReviewRepo::new();
    let impostor = objects::a_commit_impersonating_a_snapshot(&repo.context);
    keep_snapshot_ref(&repo.context.repo(), impostor.oid()).unwrap();
    repo.sweep(SWEEP_NOW);
    assert!(
        repo.is_recorded(impostor),
        "the sweep must adopt the planted ref, or this test exercises nothing",
    );
    repo.comment_on(impostor, SWEEP_NOW);

    repo.recompute_stale();

    assert!(!repo.only_thread().stale);
}

#[test]
fn a_thread_whose_commit_was_collected_goes_stale() {
    let (repo, snapshot) = a_thread_on_a_workdir_snapshot();
    objects::collect_the_object(&repo.context, snapshot);

    let changed = repo.recompute_stale();

    assert_eq!(changed, 1);
    assert!(repo.only_thread().stale);
}

#[test]
fn a_thread_whose_commit_was_collected_stays_stale() {
    let (repo, snapshot) = a_thread_on_a_workdir_snapshot();
    objects::collect_the_object(&repo.context, snapshot);
    repo.recompute_stale();

    let changed = repo.recompute_stale();

    assert_eq!(changed, 0);
    assert!(repo.only_thread().stale);
}

#[test]
fn a_thread_whose_commit_will_not_read_keeps_its_marker() {
    let (repo, snapshot) = a_thread_on_a_workdir_snapshot();
    objects::make_the_object_unreadable(&repo.context, snapshot);

    let outcome = stale::recompute(&repo.store, &repo.canonical);

    assert_eq!(
        outcome.map_err(|failure| failure.code),
        Err(Code::GitError),
        "the pass reports the read it could not make",
    );
    assert!(!repo.only_thread().stale);
}
