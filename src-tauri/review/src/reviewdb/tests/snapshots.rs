use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::commit_files;

use crate::reviewdb;
use crate::snapshot::{self, SnapshotKind};
use crate::test_review::ReviewRepo;

#[test]
fn committing_the_worktree_as_it_is_keeps_its_snapshot() {
    let repo = ReviewRepo::new();
    let first = repo.snapshot("edited", 1_000);
    commit_files(&repo.context.repo(), &[("a.txt", Some("edited"))]);

    let second = repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

    assert_eq!(second, first);
}

#[test]
fn a_changed_worktree_gets_a_snapshot_of_its_own() {
    let repo = ReviewRepo::new();
    let first = repo.snapshot("edited", 1_000);

    let second = repo.snapshot("edited again", 1_001);

    assert_ne!(second, first);
}

#[test]
fn the_snapshot_taken_last_is_the_latest() {
    let repo = ReviewRepo::new();
    repo.snapshot("edited", 1_000);

    let last = repo.snapshot("edited again", 1_001);

    assert_eq!(repo.latest_snapshots().working_tree_snapshot, Some(last));
}

#[test]
fn a_snapshot_the_repository_no_longer_holds_is_taken_again() {
    let repo = ReviewRepo::new();
    let gone = CommitId::repeating('5');
    repo.store
        .write(|transaction| {
            reviewdb::snapshots::set(
                transaction,
                &repo.canonical,
                SnapshotKind::Workdir,
                gone,
                1_000,
            )
        })
        .unwrap();

    let taken = repo.snapshot("edited", 1_001);

    assert!(repo.has_commit(taken));
}

#[test]
fn starting_another_review_keeps_the_repositorys_snapshot() {
    let repo = ReviewRepo::new();
    let taken = repo.snapshot("edited", 1_000);

    repo.start_review();

    assert_eq!(repo.latest_snapshots().working_tree_snapshot, Some(taken));
}

#[test]
fn the_index_has_a_snapshot_apart_from_the_worktrees() {
    let repo = ReviewRepo::new();
    let of_the_worktree = repo.snapshot("edited", 1_000);

    let of_the_index = repo.snapshot_kind(SnapshotKind::Index, 1_001);

    assert_ne!(of_the_index, of_the_worktree);
    let latest = repo.latest_snapshots();
    assert_eq!(latest.working_tree_snapshot, Some(of_the_worktree));
    assert_eq!(latest.index_snapshot, Some(of_the_index));
}

#[test]
fn the_files_are_read_before_the_store_is_held() {
    let repo = ReviewRepo::new();

    let minted = repo
        .snapshot_during_a_write("edited", |_| Ok(()))
        .expect("the snapshot has read the files by the time it asks for the store");

    assert!(repo.is_pinned(minted));
}

#[test]
fn a_newer_snapshot_pinned_meanwhile_stays_the_latest() {
    let repo = ReviewRepo::new();
    let mut newer = None;

    let minted = repo
        .snapshot_during_a_write("edited", |transaction| {
            repo.edit("edited again");
            let oid = snapshot::current(&repo.context.repo(), SnapshotKind::Workdir, None)?.into();
            newer = Some(oid);

            reviewdb::snapshots::set(
                transaction,
                &repo.canonical,
                SnapshotKind::Workdir,
                oid,
                1_000,
            )
        })
        .unwrap();

    assert_eq!(Some(minted), newer);
}
