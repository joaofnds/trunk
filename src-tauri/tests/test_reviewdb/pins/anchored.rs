use trunk_lib::commands::review::rendered_threads;
use trunk_review::anchor::Anchor;
use trunk_review::snapshot::{SnapshotKind, pinned_snapshot_oids};
use trunk_review::submission::submit;
use trunk_review::target::Target;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::common::snapshots;
use crate::fixtures::anchored_threads::{SWEEP_NOW, a_diff_thread_on};
use crate::fixtures::comments::{diff_anchor, on_lines, submission};

/// Unpinned, the snapshot is git's to collect, and the live thread's inline diff
/// then resolves to `CommitGone`.
#[test]
fn a_pin_survives_supersession_while_a_thread_anchors_to_it() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let anchored_oid =
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let mut anchored = submission("on uncommitted work");
    anchored.target = on_lines(Anchor {
        commit_oid: anchored_oid.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, anchored, 1_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{anchored_oid}"))
            .is_ok(),
        "a superseded snapshot a thread still anchors to must stay pinned",
    );
}

/// The sweep scopes by repo: one database holds every repo, so a thread in one
/// repo must not keep another repo's superseded pin alive. Without the
/// `repo_path` clause in `anchored_oids` this passes on the oid alone.
#[test]
fn a_thread_in_one_repo_does_not_pin_another_repos_snapshot() {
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
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // The snapshot to be superseded lives in `ctx`, and nothing in `ctx`
    // anchors to it.
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let superseded =
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    // The only thread anchored to that oid belongs to the OTHER repo.
    let mut foreign = submission("another repo's thread, same oid");
    foreign.target = on_lines(Anchor {
        commit_oid: superseded.clone(),
        ..diff_anchor()
    });
    submit(&store, &other_canonical, foreign, 1_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{superseded}"))
            .is_err(),
        "a foreign repo's thread must not keep this repo's superseded pin alive",
    );
}

/// A submit resolves its snapshot, then lands its thread in a second call. A
/// writer superseding the snapshot in between sees nothing anchored to it.
#[test]
fn a_thread_landing_during_supersession_keeps_its_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let in_flight_oid =
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    let mut late = submission("submitted before the supersession, landed after");
    late.target = on_lines(Anchor {
        commit_oid: in_flight_oid.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, late, 1_002).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{in_flight_oid}"))
            .is_ok(),
        "a snapshot whose thread was still in flight must keep its pin",
    );
}

/// A thread landing between the two sweeps clears the mark: the pin was a
/// submit in flight, not garbage. This is the interleaving that would lose a
/// comment if one observation were enough.
#[test]
fn a_thread_landing_between_sweeps_saves_its_pin() {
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
    let mut late = submission("landed between the two sweeps");
    late.target = on_lines(Anchor {
        commit_oid: in_flight.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, late, 1_003).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{in_flight}")).is_ok(),
        "a pin whose thread landed between sweeps must not be reclaimed",
    );
}

/// The end of the chain, observed rather than reasoned about: a thread that
/// lands during a supersession still renders after `git gc --prune=now`.
///
/// Every other test here asserts on refs. This one asserts on the outcome the
/// refs exist to produce — the commit surviving collection — because the whole
/// premise is that an unpinned snapshot is collected and a pinned one is not.
#[test]
fn a_thread_that_landed_during_supersession_survives_gc() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let in_flight_oid =
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    let mut late = submission("submitted before the supersession, landed after");
    late.target = on_lines(Anchor {
        commit_oid: in_flight_oid.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, late, 1_002).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let repo = git2::Repository::open(ctx.path()).unwrap();
    let oid = git2::Oid::from_str(&in_flight_oid).unwrap();
    assert!(
        repo.find_commit(oid).is_ok(),
        "the thread's anchor commit must survive gc, or its inline diff resolves CommitGone",
    );
}

#[test]
fn a_submit_spanning_two_sweeps_keeps_its_pin() {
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

    let mut late = submission("submitted before either sweep, landed after both");
    late.target = on_lines(Anchor {
        commit_oid: in_flight.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, late, 2_002).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{in_flight}")).is_ok(),
        "a pin must survive any number of sweeps while a submit that resolved it is unfinished",
    );
}

/// A snapshot oid is derived from the tree, so reverting the working tree to an
/// earlier state hands out the same oid again. The design leans on a snapshot
/// that once carried a thread never being named by a new comment; this is the
/// case where that is false, and it must not let the pin go.
#[test]
fn a_snapshot_reused_after_a_revert_is_protected_again() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // A comment on state A, later deleted: S has carried a thread and carries
    // none now, which is what makes a pin collectable.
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

    // The user reverts and starts a new comment. Point the store back at S
    // first: `snapshot::current` reuses the stored prior when the tree matches,
    // which is the path a revert takes once the store has caught up. Driving it
    // this way keeps the test off the wall clock — a snapshot commit embeds a
    // timestamp, so minting the identical commit twice only collides inside one
    // second.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    store
        .write(|tx| reviewdb::snapshots::set(tx, &canonical, SnapshotKind::Workdir, &s, 1_002))
        .unwrap();
    let reused = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_002).unwrap();
    assert_eq!(reused, s, "a reverted tree yields the same snapshot oid");

    // Another window supersedes it and sweeps while that comment is unsent.
    std::fs::write(ctx.repo_path().join("a.txt"), "state C").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_003).unwrap();
    snapshot_pins::sweep(&store, &canonical, 1_004).unwrap();

    let mut second = submission("new comment against the reused snapshot");
    second.target = on_lines(Anchor {
        commit_oid: s.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, second, 1_005).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{s}")).is_ok(),
        "handing out a snapshot again must protect it again, whatever its history",
    );
}

/// A submit that outlives the grace window — a machine asleep with the composer
/// open — finds its pin already reclaimed. The thread must not land on a commit
/// gc will collect: submitting restores the pin it needs.
#[test]
fn a_submit_outliving_the_grace_window_restores_its_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let stale = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let mut late = submission("typed before the machine slept");
    late.target = on_lines(Anchor {
        commit_oid: stale.clone(),
        ..diff_anchor()
    });
    submit(&store, &canonical, late, SWEEP_NOW + 1).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let fresh = git2::Repository::open(ctx.path()).unwrap();
    let oid = git2::Oid::from_str(&stale).unwrap();
    assert!(
        fresh.find_commit(oid).is_ok(),
        "a late submit's anchor must survive gc, not be lost silently",
    );
}

/// The keepalive namespace names the snapshots gc must not collect. A thread
/// anchored to a commit the user wrote names no snapshot, so the submit's pin
/// repair must leave the namespace alone: a ref there for an ordinary commit
/// makes `refs/trunk/review-snapshots/` stop meaning what it says, and stops it
/// answering "was this a snapshot".
#[test]
fn submitting_against_a_real_commit_pins_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap().id();

    let mut req = submission("a note on a real commit");
    req.target = on_lines(Anchor {
        commit_oid: head.to_string(),
        ..diff_anchor()
    });
    submit(&store, &canonical, req, 1_000).unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        Vec::<git2::Oid>::new(),
        "a commit the user wrote is not a review snapshot and must take no keepalive ref",
    );
}

/// The commit-note route reaches the same pin repair by a different field:
/// `add_commit_thread` sends `commit_oid` and no anchor, and the submit path
/// falls back to it. Gating one route and not the other leaves the namespace
/// just as polluted.
#[test]
fn a_commit_note_on_a_real_commit_pins_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap().id();

    let mut req = submission("a note on the commit itself");
    req.target = Target::Commit(head.to_string());
    submit(&store, &canonical, req, 1_000).unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        Vec::<git2::Oid>::new(),
        "a commit the user wrote is not a review snapshot and must take no keepalive ref",
    );
}

/// A submit whose anchor commit gc already collected still succeeds. The thread
/// is written before the pin is repaired, so failing the submit would tell the
/// user their comment was lost while it sits in the store, and invite them to
/// send it a second time.
#[test]
fn a_submit_succeeds_even_when_its_anchor_is_beyond_saving() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let stale = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();
    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let mut late = submission("submitted after gc destroyed the anchor");
    late.target = on_lines(Anchor {
        commit_oid: stale,
        ..diff_anchor()
    });

    submit(&store, &canonical, late, SWEEP_NOW + 1)
        .expect("a submit must not fail because its pin could not be repaired");

    let threads = rendered_threads(&store, &canonical, None).unwrap();
    assert_eq!(threads.len(), 1, "the comment is kept, not lost");
}

/// Marking an anchor is scoped by repo like every other query over the record.
/// Two repos with identical trees mint the same oid, so an unscoped mark would
/// flip another repo's row and make its in-flight snapshot reclaimable at once.
#[test]
fn anchoring_in_one_repo_does_not_mark_anothers_snapshot() {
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

    // The same oid on record for both repos, neither anchored yet.
    let shared = "2222222222222222222222222222222222222222".to_string();
    store
        .write(|tx| {
            reviewdb::pins::mark_minted(tx, &canonical, &shared, 1_000)?;
            reviewdb::pins::mark_minted(tx, &other_canonical, &shared, 1_000)?;
            Ok(())
        })
        .unwrap();

    store
        .write(|tx| {
            reviewdb::pins::mark_anchored(tx, &canonical, &shared, 1_001)?;
            Ok(())
        })
        .unwrap();

    // Inside the grace window, only an anchored row is reclaimable.
    let theirs = store
        .read(|c| reviewdb::pins::reclaimable(c, &other_canonical, 1_002))
        .unwrap();
    assert!(
        !theirs.contains(&shared),
        "anchoring in one repo must not make another repo's snapshot reclaimable",
    );
}

// The sweep decides and deletes in one transaction, so there is no window for a
// concurrent write to fall into. These pin the properties the window's guards
// used to protect, stated as what the sweep must never reclaim.

/// A snapshot a thread anchors to is never reclaimed, however stale its record.
#[test]
fn the_sweep_never_reclaims_an_anchored_snapshot() {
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

    std::fs::write(ctx.repo_path().join("a.txt"), "moved on").unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let fresh = git2::Repository::open(ctx.path()).unwrap();
    assert!(
        fresh
            .find_commit(git2::Oid::from_str(&anchored).unwrap())
            .is_ok(),
        "a live comment's anchor commit must survive the sweep and gc",
    );
    let _ = &repo;
}

/// The keepalive namespace holds what Trunk minted. A fetched commit claiming
/// the snapshot author must not get a ref there by being commented on.
#[test]
fn commenting_on_a_commit_claiming_the_snapshot_author_pins_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let impostor = snapshots::a_commit_impersonating_a_snapshot(&ctx);

    submit(&store, &canonical, a_diff_thread_on(&impostor), 1_000).unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        Vec::<git2::Oid>::new(),
        "a commit Trunk never minted takes no keepalive ref, whatever author it claims",
    );
}
