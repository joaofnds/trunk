use trunk_lib::commands::review::sweep_once;
use trunk_review::anchor::Anchor;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::fixtures::anchored_threads::SWEEP_NOW;
use crate::fixtures::comments::{diff_anchor, on_lines, submission};
use crate::fixtures::stored::only_review;

#[test]
fn the_sweep_reclaims_superseded_pins_nothing_anchors_to() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    let mut last_oid = String::new();
    for (i, content) in ["edit 1", "edit 2", "edit 3"].iter().enumerate() {
        std::fs::write(ctx.repo_path().join("a.txt"), content).unwrap();
        last_oid = snapshot_pins::ensure(
            &store,
            &canonical,
            SnapshotKind::Workdir,
            1_000 + i64::try_from(i).expect("the loop counter fits"),
        )
        .unwrap();
    }

    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let refs: Vec<String> = repo
        .references_glob(&format!("{}*", trunk_review::snapshot::SNAPSHOT_REF_PREFIX))
        .unwrap()
        .filter_map(std::result::Result::ok)
        .filter_map(|r| r.name().ok().map(str::to_owned))
        .collect();

    assert_eq!(
        refs,
        vec![format!(
            "{}{}",
            trunk_review::snapshot::SNAPSHOT_REF_PREFIX,
            last_oid
        )],
        "only the current pin survives the sweep",
    );
}

#[test]
fn the_sweep_leaves_the_untouched_kinds_pin_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "staged edit").unwrap();
    {
        let mut idx = repo.index().unwrap();
        idx.add_path(std::path::Path::new("a.txt")).unwrap();
        idx.write().unwrap();
    }
    let index_oid = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Index, 1_000).unwrap();
    let workdir_oid_1 =
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    // Supersede only the workdir kind.
    std::fs::write(ctx.repo_path().join("a.txt"), "staged edit\nmore").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{index_oid}")).is_ok(),
        "the untouched kind's current pin must survive the sweep",
    );
    assert!(
        repo.find_reference(&format!("{prefix}{workdir_oid_1}"))
            .is_err(),
        "the superseded kind's old pin must be reclaimed",
    );
}

#[test]
fn a_failed_store_write_leaves_the_old_pin_in_place() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let old_oid = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    // Make the store-side write of the *next* snapshot fail, simulating a
    // busy-timeout or full-disk failure between the two ref calls — SQLite
    // fires a BEFORE INSERT trigger even for the ON CONFLICT DO UPDATE path
    // `snapshots::set` uses, so this blocks both a fresh row and an update.
    store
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

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    let result = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001);

    assert!(
        result.is_err(),
        "the simulated store.write failure must propagate",
    );

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{old_oid}")).is_ok(),
        "a store.write failure must not leave the old pin unpinned — pruning \
         must wait until the new oid is durably recorded",
    );
}

#[test]
fn review_deletion_touches_no_refs() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let oid = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    submit(&store, &canonical, submission("x"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &review_id))
        .unwrap();

    let snap_ref = format!("{}{}", trunk_review::snapshot::SNAPSHOT_REF_PREFIX, oid);
    assert!(
        repo.find_reference(&snap_ref).is_ok(),
        "review deletion must not touch snapshot refs, which belong to the repository",
    );
}

/// A snapshot handed to a caller is protected until a thread anchors to it,
/// however many times the sweep runs. The submit that asked for it may still
/// be in flight, and nothing the sweep can observe distinguishes that from an
/// abandoned snapshot.
#[test]
fn a_snapshot_that_never_carried_a_thread_survives_repeated_sweeps() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let in_flight =
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    snapshot_pins::sweep(&store, &canonical, 1_002).unwrap();
    snapshot_pins::sweep(&store, &canonical, 1_003).unwrap();
    snapshot_pins::sweep(&store, &canonical, 1_004).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{in_flight}")).is_ok(),
        "a snapshot no thread has ever named must not be reclaimed",
    );
}

/// The grace window is what stops an abandoned submit's snapshot leaking
/// forever. Past it, no submit can still be holding the oid.
#[test]
fn an_abandoned_snapshot_is_reclaimed_once_the_grace_window_passes() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let abandoned =
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{abandoned}"))
            .is_err(),
        "a snapshot no submit can still hold must eventually be reclaimed",
    );
}

#[test]
fn the_sweep_reclaims_a_pin_whose_review_was_deleted() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let anchored = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut thread = submission("the only thread on this snapshot");
    thread.target = on_lines(Anchor {
        commit_oid: anchored.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, thread, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    let review_id = only_review(&store, &canonical).id;
    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &review_id))
        .unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{anchored}")).is_err(),
        "a pin whose review was deleted must be reclaimed",
    );
}

/// The current pins are what the next comment will anchor to, and they carry
/// no thread until someone comments, so they must never be candidates however
/// many times the sweep runs.
#[test]
fn the_sweep_never_reclaims_a_current_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let current = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{current}")).is_ok(),
        "the repo's current pin must survive any number of sweeps",
    );
}

/// The sweep needs a caller or it is dead code. `sweep_once` is what
/// `list_threads` runs, and it must reclaim a pin whose thread is gone —
/// through the anchored path, not by waiting out the grace window, so the test
/// does not depend on the clock.
#[test]
fn opening_the_panel_reclaims_a_pin_whose_thread_is_gone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let swept = trunk_lib::state::SweptRepos::default();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let stranded = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut thread = submission("anchored, then deleted");
    thread.target = on_lines(Anchor {
        commit_oid: stranded.clone(),
        ..diff_anchor()
    });
    let thread_id = submit(&store, &canonical, thread, 1_000).unwrap();
    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &thread_id))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    sweep_once(&store, &canonical, &swept);

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{stranded}")).is_err(),
        "opening the panel must reclaim a pin whose thread is gone",
    );
}

/// Once per process, not once per command: sweeping on every panel read would
/// put ref I/O back on the comment gesture's path. Observed through the work it
/// does — the second call must find the repo already claimed and do nothing.
#[test]
fn the_sweep_runs_once_per_process_per_repo() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let swept = trunk_lib::state::SweptRepos::default();

    // A pin that is genuinely garbage: anchored once, then its review deleted.
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let garbage = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut thread = submission("anchored, then abandoned with its review");
    thread.target = on_lines(Anchor {
        commit_oid: garbage.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, thread, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();
    let review_id = only_review(&store, &canonical).id;
    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &review_id))
        .unwrap();

    // The repo was already claimed, so no sweep runs and the garbage stays.
    let _ = swept.claim(&canonical);
    sweep_once(&store, &canonical, &swept);
    sweep_once(&store, &canonical, &swept);

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{garbage}")).is_ok(),
        "a repo already claimed this process must not be swept again",
    );
}

/// `mark_anchored` is what turns a protected snapshot into a collectable one.
/// Without it a snapshot that carried a thread stays protected for the whole
/// grace window after the thread is gone, which is the leak the window exists
/// to bound, not to cause.
#[test]
fn a_pin_becomes_collectable_as_soon_as_its_thread_is_deleted() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let oid = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut thread = submission("the only thread on this snapshot");
    thread.target = on_lines(Anchor {
        commit_oid: oid.clone(),
        ..diff_anchor()
    });
    let thread_id = submit(&store, &canonical, thread, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &thread_id))
        .unwrap();
    // Well inside the grace window: only the anchored mark can make this
    // pin collectable this soon.
    snapshot_pins::sweep(&store, &canonical, 1_002).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{oid}")).is_err(),
        "a snapshot whose thread is deleted is finished with, grace window or not",
    );
}

/// The deletion is stored before its sweep runs, so a command that failed with the sweep
/// would tell the user a deleted review is still there.
#[test]
fn a_review_is_deleted_where_the_sweep_after_it_fails() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, submission("x"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;
    let driver = ctx.review();
    std::fs::remove_dir_all(ctx.repo_path().join(".git")).unwrap();

    driver.delete_review(&review_id).unwrap();

    let reviews = store
        .read(|conn| reviewdb::reviews::list(conn, &canonical))
        .unwrap();
    assert!(reviews.is_empty());
}

/// The sweep changes nothing the panel renders, so it must not bump the store
/// revision. It runs on `list_threads`, a read: bumping there would make every
/// other window and the CLI refetch every thread on a panel open.
#[test]
fn the_sweep_does_not_bump_the_store_revision() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    let before = store.read(reviewdb::revision).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    let after = store.read(reviewdb::revision).unwrap();

    assert_eq!(before, after, "a sweep must not wake every other window");
}

/// Reclaiming a pin must drop its row too. A row left behind for a ref that is
/// gone can never be removed by anything, so the table grows without bound.
#[test]
fn reclaiming_a_pin_forgets_its_record() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let gone = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let rows = store
        .read(|c| reviewdb::pins::reclaimable(c, &canonical, SWEEP_NOW))
        .unwrap();
    assert!(
        !rows.contains(&gone),
        "a reclaimed pin's record must go with it",
    );
}

/// One database holds every repo, so the sweep's record must be scoped by repo
/// like every other query over it. An unscoped read would offer another repo's
/// oids as this repo's garbage.
#[test]
fn one_repos_pin_records_do_not_leak_into_another() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let other = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let mine = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    let theirs = store
        .read(|c| reviewdb::pins::reclaimable(c, &other_canonical, SWEEP_NOW))
        .unwrap();

    assert!(
        !theirs.contains(&mine),
        "another repo's snapshot must not appear among this repo's records",
    );
}

/// The same scoping on the write side: forgetting this repo's pin must not
/// delete another repo's record of the same oid.
#[test]
fn forgetting_one_repos_pin_leaves_anothers_record_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let other = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // The same oid on record for two repos: snapshots are content-derived, so
    // two repos with identical trees genuinely produce one oid.
    let shared = "1111111111111111111111111111111111111111".to_string();
    store
        .write(|tx| {
            reviewdb::pins::mark_minted(tx, &canonical, &shared, 1_000)?;
            reviewdb::pins::mark_minted(tx, &other_canonical, &shared, 1_000)?;
            Ok(())
        })
        .unwrap();

    store
        .write(|tx| reviewdb::pins::forget(tx, &canonical, std::slice::from_ref(&shared)))
        .unwrap();

    let theirs = store
        .read(|c| reviewdb::pins::reclaimable(c, &other_canonical, SWEEP_NOW))
        .unwrap();
    assert!(
        theirs.contains(&shared),
        "forgetting one repo's record must leave another repo's alone",
    );
}

/// The two snapshot kinds are tracked in one table keyed by oid alone.
/// Superseding one kind must not offer the other kind's current pin as garbage.
#[test]
fn superseding_one_kind_does_not_expose_the_others_current_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "staged and unstaged agree").unwrap();
    {
        let mut idx = repo.index().unwrap();
        idx.add_path(std::path::Path::new("a.txt")).unwrap();
        idx.write().unwrap();
    }
    let index_oid = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Index, 1_000).unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "only the workdir moves on").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{index_oid}")).is_ok(),
        "the index kind's current pin must survive the workdir kind's supersession",
    );
}

/// A snapshot handed out again is protected again, whatever it was before. This
/// is the revert case: snapshot oids come from the tree, so undoing an edit
/// hands out the same oid a second time.
#[test]
fn a_snapshot_handed_out_again_is_not_reclaimed() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // S carried a thread that is now deleted: without a regrant it is garbage.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let s = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut first = submission("comment on state A");
    first.target = on_lines(Anchor {
        commit_oid: s.clone(),
        ..diff_anchor()
    });
    let first_id = submit(&store, &canonical, first, 1_000).unwrap();
    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &first_id))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "state B").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    // The user reverts: a composer is handed S again, so it is live once more.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let again = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_002).unwrap();
    assert_eq!(again, s, "the reverted tree hands out the same oid");

    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{s}")).is_ok(),
        "a snapshot handed out again must be protected again",
    );
}

/// A stress check, not a proof. What makes a mint safe against the sweep is
/// that the sweep holds the store lock across its git work, so the two cannot
/// interleave at all — a property of the structure, not of any guard. This
/// drives them against each other anyway, because a structural claim that is
/// never exercised is a claim nobody has tried to break.
#[test]
fn a_snapshot_handed_out_under_a_concurrent_sweep_is_pinned() {
    use std::sync::Arc;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = Arc::new(ctx.repo_path().canonicalize().unwrap());
    let store = Arc::new(reviewdb::open(ctx.data_dir()).unwrap());
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "state B").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    let sweeper = {
        let store = Arc::clone(&store);
        let canonical = Arc::clone(&canonical);
        std::thread::spawn(move || {
            for _ in 0..40 {
                snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
            }
        })
    };

    // Never assert WHICH oid comes back: identity across a revert is the
    // sibling test's property. The property here is that whatever is handed
    // out is pinned when it is handed out.
    let repo_path = ctx.repo_path().to_path_buf();
    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    for i in 0..40 {
        let content = if i % 2 == 0 { "state A" } else { "state B" };
        std::fs::write(repo_path.join("a.txt"), content).unwrap();
        let handed =
            snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_002 + i).unwrap();

        assert!(
            repo.find_reference(&format!("{prefix}{handed}")).is_ok(),
            "a snapshot handed to a composer must be pinned, sweeper or not",
        );
    }

    sweeper.join().unwrap();
}

/// The sweep and a mint both touch git and the store. Making only the sweep
/// atomic left the mint's own gap: it pinned the ref, then wrote the row, and a
/// sweep landing between saw a snapshot it could call garbage while a composer
/// already held it. Both writers must move the two stores together.
#[test]
fn a_mint_and_a_sweep_cannot_interleave() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // S carried a thread that is now gone, so it is reclaimable without waiting
    // out the grace window — the case the grace window does not cover.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let s = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut first = submission("comment on state A");
    first.target = on_lines(Anchor {
        commit_oid: s,
        ..diff_anchor()
    });
    let first_id = submit(&store, &canonical, first, 1_000).unwrap();
    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &first_id))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "state B").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    // The user reverts: the composer is handed S again. A sweep running at any
    // point around this must not be able to see S unpinned-but-unrecorded.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let handed = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_002).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let mut late = submission("the comment the composer was holding");
    late.target = on_lines(Anchor {
        commit_oid: handed.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, late, SWEEP_NOW).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let fresh = git2::Repository::open(ctx.path()).unwrap();
    assert!(
        fresh
            .find_commit(git2::Oid::from_str(&handed).unwrap())
            .is_ok(),
        "a snapshot handed to a composer must survive a sweep and gc",
    );
}
