use trunk_lib::commands::review::sweep_once;
use trunk_lib::state::SweptRepos;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::{reviewdb, snapshot_pins};

use crate::reviewdb::fixtures::anchored_threads::SWEEP_NOW;
use crate::reviewdb::fixtures::comments::submission;
use crate::reviewdb::fixtures::review_repo::ReviewRepo;
use crate::reviewdb::fixtures::stored::only_review;

#[test]
fn the_sweep_reclaims_superseded_pins_nothing_anchors_to() {
    let repo = ReviewRepo::new();
    repo.snapshot("edit 1", 1_000);
    repo.snapshot("edit 2", 1_001);
    let current = repo.snapshot("edit 3", 1_002);

    repo.sweep(SWEEP_NOW);

    assert_eq!(repo.pins(), [current]);
}

#[test]
fn the_sweep_leaves_the_untouched_kinds_pin_alone() {
    let repo = ReviewRepo::new();
    repo.edit("staged edit");
    repo.stage();
    let index = repo.snapshot_kind(SnapshotKind::Index, 1_000);
    repo.snapshot_kind(SnapshotKind::Workdir, 1_000);
    let workdir = repo.snapshot("staged edit\nmore", 1_001);

    repo.sweep(SWEEP_NOW);

    let mut kept = [index, workdir];
    kept.sort();
    let mut pins = repo.pins();
    pins.sort();
    assert_eq!(pins, kept);
}

/// The new snapshot is pinned before it is recorded, so a store that is busy or full fails
/// between the two. The trigger stands in for that failure, and `BEFORE INSERT` fires for
/// the update half of an upsert too.
#[test]
fn a_failed_store_write_leaves_the_old_pin_in_place() {
    let repo = ReviewRepo::new();
    let old = repo.snapshot("edit 1", 1_000);
    repo.store
        .write(|tx| {
            tx.execute(
                "CREATE TRIGGER fail_snapshot_write BEFORE INSERT ON repo_snapshots
                 BEGIN SELECT RAISE(ABORT, 'simulated store.write failure'); END",
                [],
            )
            .map_err(reviewdb::sqlite_error)?;
            Ok(())
        })
        .unwrap();
    repo.edit("edit 2");

    let failed = snapshot_pins::ensure(&repo.store, &repo.canonical, SnapshotKind::Workdir, 1_001);

    assert!(failed.is_err());
    assert!(repo.is_pinned(&old));
}

#[test]
fn review_deletion_touches_no_refs() {
    let repo = ReviewRepo::new();
    let snapshot = repo.snapshot("edited", 1_000);
    submit(&repo.store, &repo.canonical, submission("x"), 1_000).unwrap();

    repo.delete_review();

    assert!(repo.is_pinned(&snapshot));
}

/// The submit that asked for the snapshot may still be in flight, and nothing the sweep
/// can observe distinguishes that from an abandoned one.
#[test]
fn a_snapshot_that_never_carried_a_thread_survives_repeated_sweeps() {
    let repo = ReviewRepo::new();
    let in_flight = repo.snapshot("edit 1", 1_000);
    repo.snapshot("edit 2", 1_001);

    repo.sweep(1_002);
    repo.sweep(1_003);
    repo.sweep(1_004);

    assert!(repo.is_pinned(&in_flight));
}

#[test]
fn an_abandoned_snapshot_is_reclaimed_once_the_grace_window_passes() {
    let repo = ReviewRepo::new();
    let abandoned = repo.snapshot("edit 1", 1_000);
    repo.snapshot("edit 2", 1_001);

    repo.sweep(SWEEP_NOW);

    assert!(!repo.is_pinned(&abandoned));
}

#[test]
fn the_sweep_reclaims_a_pin_whose_review_was_deleted() {
    let repo = ReviewRepo::new();
    let anchored = repo.snapshot("edit 1", 1_000);
    repo.comment_on(&anchored, 1_000);
    repo.snapshot("edit 2", 1_001);
    repo.delete_review();

    repo.sweep(1_002);

    assert!(!repo.is_pinned(&anchored));
}

/// The current pins carry no thread until someone comments, and they are what the next
/// comment anchors to.
#[test]
fn the_sweep_never_reclaims_a_current_pin() {
    let repo = ReviewRepo::new();
    let current = repo.snapshot("edited", 1_000);

    repo.sweep(SWEEP_NOW);
    repo.sweep(SWEEP_NOW);

    assert!(repo.is_pinned(&current));
}

/// `sweep_once` is what listing the threads runs.
#[test]
fn opening_the_panel_reclaims_a_pin_whose_thread_is_gone() {
    let repo = ReviewRepo::new();
    let stranded = repo.snapshot_with_a_deleted_thread("edit 1", 1_000);
    repo.snapshot("edit 2", 1_001);

    sweep_once(&repo.store, &repo.canonical, &SweptRepos::default());

    assert!(!repo.is_pinned(&stranded));
}

/// Sweeping on every read of the panel would put ref I/O on the path of each comment.
#[test]
fn the_sweep_runs_once_per_process_per_repo() {
    let repo = ReviewRepo::new();
    let swept = SweptRepos::default();
    sweep_once(&repo.store, &repo.canonical, &swept);
    let garbage = repo.snapshot_with_a_deleted_thread("edit 1", 1_000);
    repo.snapshot("edit 2", 1_001);

    sweep_once(&repo.store, &repo.canonical, &swept);

    assert!(repo.is_pinned(&garbage));
}

#[test]
fn a_pin_becomes_collectable_as_soon_as_its_thread_is_deleted() {
    let repo = ReviewRepo::new();
    let snapshot = repo.snapshot_with_a_deleted_thread("edit 1", 1_000);
    repo.snapshot("edit 2", 1_001);

    repo.sweep(1_002);

    assert!(!repo.is_pinned(&snapshot));
}

/// The deletion is stored before its sweep runs, so a command that failed with the sweep
/// would tell the user a deleted review is still there.
#[test]
fn a_review_is_deleted_where_the_sweep_after_it_fails() {
    let repo = ReviewRepo::new();
    submit(&repo.store, &repo.canonical, submission("x"), 1_000).unwrap();
    let review_id = only_review(&repo.store, &repo.canonical).id;
    let driver = repo.ctx.review();
    std::fs::remove_dir_all(repo.ctx.repo_path().join(".git")).unwrap();

    driver.delete_review(&review_id).unwrap();

    let reviews = repo
        .store
        .read(|conn| reviewdb::reviews::list(conn, &repo.canonical))
        .unwrap();
    assert!(reviews.is_empty());
}

/// Listing the threads runs the sweep, so a bump would make every other window and the CLI
/// fetch every thread again each time a panel opens.
#[test]
fn the_sweep_does_not_bump_the_store_revision() {
    let repo = ReviewRepo::new();
    repo.snapshot_with_a_deleted_thread("edit 1", 1_000);
    repo.snapshot("edit 2", 1_001);
    let before = repo.store.read(reviewdb::revision).unwrap();

    let reclaimed = repo.sweep(SWEEP_NOW);

    assert_eq!(reclaimed, 1);
    assert_eq!(repo.store.read(reviewdb::revision).unwrap(), before);
}

/// Nothing else could ever remove a row left behind for a ref that is gone, so the table
/// would grow without bound.
#[test]
fn reclaiming_a_pin_forgets_its_record() {
    let repo = ReviewRepo::new();
    let gone = repo.snapshot("edit 1", 1_000);
    repo.snapshot("edit 2", 1_001);

    repo.sweep(SWEEP_NOW);

    assert!(!repo.is_recorded(&gone));
}

/// The two kinds share one table keyed by oid alone.
#[test]
fn superseding_one_kind_does_not_expose_the_others_current_pin() {
    let repo = ReviewRepo::new();
    repo.edit("staged and unstaged agree");
    repo.stage();
    let index = repo.snapshot_kind(SnapshotKind::Index, 1_000);
    repo.snapshot_kind(SnapshotKind::Workdir, 1_000);
    repo.snapshot("only the workdir moves on", 1_001);

    repo.sweep(SWEEP_NOW);

    assert!(repo.is_pinned(&index));
}

/// Snapshot oids come from the tree, so undoing an edit hands out the same oid again.
#[test]
fn a_snapshot_handed_out_again_is_not_reclaimed() {
    let repo = ReviewRepo::new();
    let snapshot = repo.snapshot_with_a_deleted_thread("state A", 1_000);
    repo.snapshot("state B", 1_001);

    let again = repo.snapshot("state A", 1_002);
    repo.sweep(SWEEP_NOW);

    assert_eq!(again, snapshot);
    assert!(repo.is_pinned(&snapshot));
}

/// The sweep holds the store's lock across its git work, so the two cannot interleave. This
/// drives them against each other to give that claim a chance to break.
#[test]
fn a_snapshot_handed_out_under_a_concurrent_sweep_is_pinned() {
    let repo = ReviewRepo::new();
    repo.snapshot("state A", 1_000);
    repo.snapshot("state B", 1_001);

    std::thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..40 {
                repo.sweep(SWEEP_NOW);
            }
        });

        for (now, content) in (1_002..1_042).zip(["state A", "state B"].iter().cycle()) {
            let handed_out = repo.snapshot(content, now);

            assert!(repo.is_pinned(&handed_out));
        }
    });
}

#[test]
fn a_comment_held_across_a_sweep_keeps_its_commit() {
    let repo = ReviewRepo::new();
    repo.snapshot_with_a_deleted_thread("state A", 1_000);
    repo.snapshot("state B", 1_001);
    let held = repo.snapshot("state A", 1_002);

    repo.sweep(SWEEP_NOW);
    repo.comment_on(&held, SWEEP_NOW);
    repo.collect_garbage();

    assert!(repo.has_commit(&held));
}
