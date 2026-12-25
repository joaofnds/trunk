use trunk_git::commit_id::CommitId;
use trunk_review::snapshot::{SnapshotKind, snapshot};
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::review_repo::ReviewRepo;

#[test]
fn ensure_snapshot_reuses_the_repos_prior_oid() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let first = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let second = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    assert_eq!(
        first, second,
        "an unchanged worktree must reuse the stored snapshot — without a prior, \
         get-or-create degenerates and every submit mints a fresh snapshot commit",
    );
}

#[test]
fn a_stored_snapshot_the_repo_no_longer_holds_is_minted_again() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let collected = CommitId::repeating('5');
    store
        .write(|tx| {
            reviewdb::snapshots::set(tx, &canonical, SnapshotKind::Workdir, collected, 1_000)
        })
        .unwrap();

    let minted = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_001).unwrap();

    let repo = git2::Repository::open(ctx.path()).unwrap();
    assert_ne!(minted, collected);
    assert!(
        repo.find_commit(minted.oid()).is_ok(),
        "a gc'd or rebuilt repo must still take a comment on its working tree",
    );
}

#[test]
fn a_changed_worktree_mints_a_fresh_snapshot() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let first = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    let second = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    assert_ne!(
        first, second,
        "a changed tree supersedes the prior snapshot"
    );
    assert_eq!(
        store
            .read(|conn| reviewdb::snapshots::get(conn, &canonical))
            .unwrap()
            .working_tree_snapshot,
        Some(second),
        "the stored pointer tracks the latest snapshot",
    );
}

#[test]
fn snapshots_are_per_repo_not_per_review() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let oid = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    // A second review for the same repo — the snapshot is not scoped to either.
    let second_review = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("another"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &second_review))
        .unwrap();

    assert_eq!(
        store
            .read(|conn| reviewdb::snapshots::get(conn, &canonical))
            .unwrap()
            .working_tree_snapshot,
        Some(oid),
        "switching the active review must not change which snapshot the repo is pinned to",
    );
}

#[test]
fn the_two_snapshot_kinds_are_tracked_apart() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let workdir = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let index = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Index, 1_000).unwrap();

    let stored = store
        .read(|conn| reviewdb::snapshots::get(conn, &canonical))
        .unwrap();
    assert_eq!(stored.working_tree_snapshot, Some(workdir));
    assert_eq!(stored.index_snapshot, Some(index));
    assert_ne!(
        stored.working_tree_snapshot, stored.index_snapshot,
        "an unstaged comment dedups against the workdir tree, a staged one against the index",
    );
}

/// Reading every changed file takes as long as the files are large, and no review anywhere
/// can be written while the store is held.
#[test]
fn the_files_are_read_before_the_store_is_held() {
    let repo = ReviewRepo::new();

    let minted = repo
        .snapshot_during_a_write("edited", |_| Ok(()))
        .expect("the snapshot has read the files by the time it asks for the store");

    assert!(repo.is_pinned(minted));
}

/// Two windows may snapshot the same repository at once, and the one that read the older
/// files may write last.
#[test]
fn a_newer_snapshot_pinned_meanwhile_stays_the_latest() {
    let repo = ReviewRepo::new();
    let mut newer = None;

    let minted = repo
        .snapshot_during_a_write("edited", |tx| {
            repo.edit("edited again");
            let oid = snapshot(&repo.ctx.repo(), SnapshotKind::Workdir)?.into();
            newer = Some(oid);
            reviewdb::snapshots::set(tx, &repo.canonical, SnapshotKind::Workdir, oid, 1_000)
        })
        .unwrap();

    assert_eq!(Some(minted), newer);
}
