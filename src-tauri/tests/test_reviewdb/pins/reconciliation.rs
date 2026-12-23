use trunk_review::anchor::Anchor;
use trunk_review::reviewdb::stale;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::common::repository_manifest::repository_manifest;
use crate::fixtures::anchored_threads::SWEEP_NOW;
use crate::fixtures::comments::{diff_anchor, on_lines, submission};

/// Every ref under the snapshot prefix, as git sees it.
fn pin_refs(repo: &git2::Repository) -> Vec<String> {
    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    repo.references_glob(&format!("{prefix}*"))
        .unwrap()
        .names()
        .filter_map(|n| n.ok().map(|n| n.trim_start_matches(prefix).to_owned()))
        .collect()
}

fn pins_forget_one(
    tx: &rusqlite::Transaction,
    canonical: &std::path::Path,
    oid: &str,
) -> Result<(), trunk_git::error::TrunkError> {
    reviewdb::pins::forget(tx, canonical, std::slice::from_ref(&oid.to_string()))
}

/// A pin minted before the record existed has no row, so the sweep has no
/// grounds to reclaim it and would otherwise keep it forever. Every pin in a
/// store that predates this feature is in that state.
#[test]
fn a_pin_with_no_record_is_eventually_reclaimed() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // A pin exactly as an older build left it: a ref, and no row.
    std::fs::write(ctx.repo_path().join("a.txt"), "legacy").unwrap();
    let legacy = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "current").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();
    store
        .write(|tx| pins_forget_one(tx, &canonical, &legacy))
        .unwrap();

    // Adopting it must not delete it on sight: an unknown ref is not proof of
    // garbage, which is the assumption that caused the original defect.
    snapshot_pins::sweep(&store, &canonical, 1_002).unwrap();
    assert!(
        pin_refs(&repo).contains(&legacy),
        "an unknown pin must be adopted, not deleted on sight",
    );

    // Once adopted it ages out like any other never-anchored snapshot.
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    assert!(
        !pin_refs(&repo).contains(&legacy),
        "an adopted pin must age out like any other",
    );
}

/// A row whose ref is gone — removed by a manual gc, another tool, or a sweep
/// whose deletion never ran — describes a pin that no longer exists. Nothing
/// else would ever remove it.
#[test]
fn a_record_with_no_ref_is_dropped() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let oid = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    // Someone else removes the ref, leaving the row behind.
    trunk_review::snapshot::prune_snapshot_ref(&repo, git2::Oid::from_str(&oid).unwrap()).unwrap();

    snapshot_pins::sweep(&store, &canonical, 1_001).unwrap();

    let still_recorded = store
        .read(|c| reviewdb::pins::recorded(c, &canonical, &oid))
        .unwrap();
    assert!(
        !still_recorded,
        "a record for a ref that is gone must be dropped",
    );
}

/// Reconciliation adopts unknown refs, so it must not adopt one into being
/// reclaimed: a pin a thread anchors to stays, whatever the record said.
#[test]
fn reconciliation_never_reclaims_an_anchored_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "commented").unwrap();
    let anchored = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut thread = submission("a live comment");
    thread.target = on_lines(Anchor {
        commit_oid: anchored.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, thread, 1_000).unwrap();

    // Wipe the record, so reconciliation meets this pin as an unknown one.
    store
        .write(|tx| pins_forget_one(tx, &canonical, &anchored))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "moved on").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    assert!(
        pin_refs(&repo).contains(&anchored),
        "a pin a thread anchors to must survive reconciliation and the sweep",
    );
}

/// The same for the repo's current snapshots, which carry no thread until
/// someone comments and must never be adopted into garbage.
#[test]
fn reconciliation_never_reclaims_a_current_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let current = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    store
        .write(|tx| pins_forget_one(tx, &canonical, &current))
        .unwrap();

    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    assert!(
        pin_refs(&repo).contains(&current),
        "the repo's current pin must survive reconciliation and the sweep",
    );
}

/// A ref that will not delete — locked by a concurrent gc, or a permission
/// problem — must not strand the rest of the batch. Those would keep their refs
/// with no record, needing another reconciliation pass to be seen again.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn one_undeletable_ref_does_not_strand_the_rest_of_the_batch() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // Three superseded pins, none anchored: all three are garbage.
    let mut garbage = Vec::new();
    for (i, content) in ["one", "two", "three"].iter().enumerate() {
        std::fs::write(ctx.repo_path().join("a.txt"), content).unwrap();
        garbage.push(
            snapshot_pins::ensure(
                &store,
                &canonical,
                SnapshotKind::Workdir,
                1_000 + i64::try_from(i).expect("the loop counter fits"),
            )
            .unwrap(),
        );
    }
    std::fs::write(ctx.repo_path().join("a.txt"), "current").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_003).unwrap();

    // Pack the refs, then make the loose-ref directory unwritable: deleting a
    // packed ref rewrites packed-refs and needs a lock file in that directory,
    // so every deletion in this batch fails.
    std::process::Command::new("git")
        .args(["pack-refs", "--all"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    let refs_dir = ctx.repo_path().join(".git");
    let original = std::fs::metadata(&refs_dir).unwrap().permissions();
    let mut locked = original.clone();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        locked.set_mode(0o500);
    }
    std::fs::set_permissions(&refs_dir, locked).unwrap();

    let swept = snapshot_pins::sweep(&store, &canonical, SWEEP_NOW);

    std::fs::set_permissions(&refs_dir, original).unwrap();

    assert!(
        swept.is_ok(),
        "a batch of failing deletions must not fail the sweep: {swept:?}",
    );
    for oid in &garbage {
        assert!(
            pin_refs(&repo).contains(oid),
            "every ref survives when none could be deleted",
        );
    }

    // With the directory writable again, the next sweep clears all three: none
    // was stranded without a record.
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    for oid in &garbage {
        assert!(
            !pin_refs(&repo).contains(oid),
            "a later sweep must reclaim what an earlier one could not",
        );
    }
}

/// The refs are walked before the reconciling transaction opens, so a snapshot
/// minted in between has a live ref that the walk never saw. Its row must not
/// be dropped as though the ref were gone: the record would then lie about a
/// pin an in-flight submit is holding.
#[test]
fn reconciliation_keeps_the_row_of_a_ref_minted_after_the_walk() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // A row minted at the same instant the sweep reconciles, for an oid the
    // sweep's own ref walk did not return.
    let unseen = "3333333333333333333333333333333333333333".to_string();
    store
        .write(|tx| reviewdb::pins::mark_minted(tx, &canonical, &unseen, 5_000))
        .unwrap();

    let empty: Vec<String> = Vec::new();
    store
        .write(|tx| reviewdb::pins::reconcile(tx, &canonical, &empty, 5_000))
        .unwrap();

    let survived = store
        .read(|c| reviewdb::pins::recorded(c, &canonical, &unseen))
        .unwrap();
    assert!(
        survived,
        "a row minted after the ref walk must outlive reconciliation",
    );
}

/// Adoption stamps the current time, which is what makes an unknown pin age out
/// through the grace window instead of being deleted on sight. Written with a
/// realistic clock: at `1_000`-scale constants the grace subtraction goes
/// negative and any mint time passes, so the assertion proves nothing.
#[test]
fn an_adopted_pin_is_stamped_with_the_time_it_was_adopted() {
    const NOW: i64 = 1_756_000_000;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "legacy").unwrap();
    let legacy = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, NOW).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "current").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, NOW + 1).unwrap();
    store
        .write(|tx| reviewdb::pins::forget(tx, &canonical, std::slice::from_ref(&legacy)))
        .unwrap();

    snapshot_pins::sweep(&store, &canonical, NOW + 2).unwrap();

    assert!(
        pin_refs(&repo).contains(&legacy),
        "an adopted pin must be stamped now, not with a time already past grace",
    );
}

/// Reconciliation runs before the decision reads so the decision sees the
/// record as it stands, not as it stood before the refs were walked. The half
/// that matters is dropping vanished rows: a row for a ref that is gone must
/// not still be offered to the decision as a live pin.
#[test]
fn the_decision_sees_the_reconciled_record() {
    const NOW: i64 = 1_756_000_000;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "gone").unwrap();
    let vanished = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, NOW).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "current").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, NOW + 1).unwrap();

    // Something else removed the ref, leaving the row behind.
    trunk_review::snapshot::prune_snapshot_ref(&repo, git2::Oid::from_str(&vanished).unwrap())
        .unwrap();

    let reclaimed = snapshot_pins::sweep(&store, &canonical, NOW + 100_000).unwrap();

    assert_eq!(
        reclaimed, 0,
        "a row whose ref is already gone must be dropped by reconciliation, not counted as reclaimed work",
    );
    assert!(
        !store
            .read(|c| reviewdb::pins::recorded(c, &canonical, &vanished))
            .unwrap(),
        "the vanished row must be gone",
    );
}

#[test]
fn empty_review_recomputation_leaves_the_repository_untouched() {
    let ctx = TestContext::builder()
        .with_file("tracked.txt", "tracked")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("untracked.txt"), "untracked").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let before = repository_manifest(ctx.repo_path());

    let first = stale::recompute(&store, &canonical).unwrap();
    let second = stale::recompute(&store, &canonical).unwrap();

    assert_eq!((first, second), (0, 0));
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}
