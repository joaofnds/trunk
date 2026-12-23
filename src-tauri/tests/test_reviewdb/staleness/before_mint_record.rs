use trunk_review::reviewdb::{drafts, stale};
use trunk_review::snapshot::{SnapshotKind, pinned_snapshot_oids};
use trunk_review::submission::submit;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::common::snapshots;
use crate::fixtures::anchored_threads::{SWEEP_NOW, a_diff_thread_on};
use crate::fixtures::comments::draft;
use crate::fixtures::earlier_schema::upgraded_from_v8;
use crate::fixtures::stored::only_thread;

fn stage(repo: &git2::Repository, workdir: &std::path::Path, content: &str) {
    std::fs::write(workdir.join("a.txt"), content).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("a.txt")).unwrap();
    index.write().unwrap();
}

/// A v8 build minted snapshots without recording them. A thread on one of
/// them must keep going stale after the upgrade, or the upgrade would tell its
/// reader that superseded code is current.
#[test]
fn a_thread_on_a_snapshot_minted_before_the_mint_record_still_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let legacy = trunk_review::snapshot::snapshot(&repo, SnapshotKind::Workdir)
        .unwrap()
        .to_string();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, a_diff_thread_on(&legacy), 1_000).unwrap();
    let store = upgraded_from_v8(&ctx, store);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a thread on a snapshot from before the upgrade still describes superseded code",
    );
}

/// A draft outlives a restart, so it can carry a pre-upgrade snapshot into a
/// thread submitted after the upgrade.
#[test]
fn a_draft_on_a_snapshot_minted_before_the_mint_record_goes_stale_once_submitted() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let legacy = trunk_review::snapshot::snapshot(&repo, SnapshotKind::Workdir)
        .unwrap()
        .to_string();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let drafted = a_diff_thread_on(&legacy);
    drafts::autosave(
        &store,
        &canonical,
        &draft("half typed", drafted.target.anchor().cloned()),
        1_000,
    )
    .unwrap();
    let store = upgraded_from_v8(&ctx, store);
    submit(&store, &canonical, drafted, 2_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a draft written before the upgrade still names a snapshot",
    );
}

/// Freezing every anchor a store held at the upgrade freezes real commits too,
/// and those are most of them. The author still tells them apart. The thread
/// anchors to HEAD's parent, whose tree the index no longer matches: on HEAD a
/// snapshot would read current anyway, and the test could not tell a real
/// commit from one taken for a snapshot.
#[test]
fn a_thread_on_a_real_commit_from_before_the_mint_record_never_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .with_file("a.txt", "two")
        .with_commit("c2")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let parent = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .parent_id(0)
        .unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(
        &store,
        &canonical,
        a_diff_thread_on(&parent.to_string()),
        1_000,
    )
    .unwrap();
    let store = upgraded_from_v8(&ctx, store);

    stale::recompute(&store, &canonical).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a commit-diff thread from before the upgrade never goes stale either",
    );
}

/// The price of keeping pre-upgrade markers: an oid commented on before the
/// upgrade is judged by its author, so a fetched commit claiming the snapshot
/// author still reads as one. Pinned here so the residual stays a decision and
/// is never rediscovered as a defect. Only a commit commented on before the
/// upgrade pays it.
#[test]
fn a_commit_claiming_the_snapshot_author_commented_on_before_the_mint_record_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let impostor = snapshots::a_commit_impersonating_a_snapshot(&ctx);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit(&store, &canonical, a_diff_thread_on(&impostor), 1_000).unwrap();
    let store = upgraded_from_v8(&ctx, store);

    stale::recompute(&store, &canonical).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "this residual was accepted in doc-158: a change that removes it reverses that decision",
    );
}

/// A v8 store's current snapshot pointer may be named by no thread or draft.
/// The pointer is the v8 mint record, so a thread submitted on it after the
/// upgrade still anchors to a snapshot.
#[test]
fn a_snapshot_minted_before_the_mint_record_and_submitted_after_it_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let in_flight =
        snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let store = upgraded_from_v8(&ctx, store);
    submit(&store, &canonical, a_diff_thread_on(&in_flight), 2_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    stale::recompute(&store, &canonical).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a snapshot Trunk minted before the upgrade is still a snapshot",
    );
}

/// A staged comment's snapshot is the index pointer, the other half of the v8
/// mint record the upgrade copies.
#[test]
fn a_staged_snapshot_minted_before_the_mint_record_and_submitted_after_it_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    stage(&repo, ctx.repo_path(), "staged");
    let in_flight = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Index, 1_000).unwrap();
    let store = upgraded_from_v8(&ctx, store);
    submit(&store, &canonical, a_diff_thread_on(&in_flight), 2_000).unwrap();

    stage(&repo, ctx.repo_path(), "staged again");
    stale::recompute(&store, &canonical).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a staged snapshot Trunk minted before the upgrade is still a snapshot",
    );
}

/// The upgrade puts a v8 snapshot pointer in the mint record, so a pin lost
/// after the upgrade is repaired by the next submit, as a pin minted after it
/// would be.
#[test]
fn a_submit_after_the_upgrade_pins_a_snapshot_pointer_from_before_the_mint_record_again() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let pointer = snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();
    let store = upgraded_from_v8(&ctx, store);
    trunk_review::snapshot::prune_snapshot_ref(&repo, git2::Oid::from_str(&pointer).unwrap())
        .unwrap();
    snapshot_pins::sweep(&store, &canonical, SWEEP_NOW).unwrap();

    submit(&store, &canonical, a_diff_thread_on(&pointer), SWEEP_NOW).unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        vec![git2::Oid::from_str(&pointer).unwrap()],
        "a snapshot pointer from before the upgrade is in the mint record, so its pin is repaired",
    );
}

/// A collected anchor is stale whatever it was, because the excerpt is the
/// only copy of the code left. Knowing Trunk never minted the oid must not
/// skip the check that the object is gone.
#[test]
fn a_thread_on_a_collected_commit_trunk_never_minted_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let rebased_away = snapshots::a_commit_off_every_branch(&ctx);
    submit(&store, &canonical, a_diff_thread_on(&rebased_away), 1_000).unwrap();
    snapshots::collect_the_object(&ctx, &rebased_away);

    stale::recompute(&store, &canonical).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "the excerpt is all that is left of a collected commit",
    );
}

/// The second residual doc-158 accepts: a snapshot from before the mint record
/// whose pin was reclaimed is not pinned again by a submit after the upgrade,
/// since only the record may say an oid is Trunk's to pin. Pinned here so the
/// decision is never reversed unseen.
#[test]
fn a_submit_after_the_upgrade_does_not_pin_a_snapshot_from_before_the_mint_record() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let legacy = trunk_review::snapshot::snapshot(&repo, SnapshotKind::Workdir)
        .unwrap()
        .to_string();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let drafted = a_diff_thread_on(&legacy);
    drafts::autosave(
        &store,
        &canonical,
        &draft("half typed", drafted.target.anchor().cloned()),
        1_000,
    )
    .unwrap();
    let store = upgraded_from_v8(&ctx, store);

    submit(&store, &canonical, drafted, 2_000).unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        Vec::<git2::Oid>::new(),
        "this residual was accepted in doc-158: a change that pins it reverses that decision",
    );
}
