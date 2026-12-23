//! A v8 build minted snapshots without recording them, so after an upgrade an oid it named
//! is judged by its author.

use trunk_review::reviewdb::drafts;
use trunk_review::snapshot::{SnapshotKind, snapshot};

use crate::common::context::TestContext;
use crate::common::snapshots;
use crate::reviewdb::fixtures::anchored_threads::{SWEEP_NOW, a_diff_thread_on};
use crate::reviewdb::fixtures::comments::draft;
use crate::reviewdb::fixtures::review_repo::{NO_PINS, ReviewRepo};

/// A snapshot of the working tree that no pin and no record names.
fn unrecorded_snapshot(repo: &ReviewRepo) -> String {
    repo.edit("edited");
    let oid = snapshot(&repo.ctx.repo(), SnapshotKind::Workdir).unwrap();
    oid.to_string()
}

fn save_a_draft_on(repo: &ReviewRepo, oid: &str) {
    let anchor = a_diff_thread_on(oid).target.anchor().cloned();
    drafts::autosave(
        &repo.store,
        &repo.canonical,
        &draft("half typed", anchor),
        1_000,
    )
    .unwrap();
}

#[test]
fn a_thread_on_a_snapshot_goes_stale() {
    let repo = ReviewRepo::new();
    let legacy = unrecorded_snapshot(&repo);
    repo.comment_on(&legacy, 1_000);
    let repo = repo.upgraded_from_v8();

    repo.edit("edited again");
    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

/// A draft outlives a restart, so one written before the upgrade can be sent after it.
#[test]
fn a_draft_on_a_snapshot_goes_stale_once_submitted() {
    let repo = ReviewRepo::new();
    let legacy = unrecorded_snapshot(&repo);
    save_a_draft_on(&repo, &legacy);
    let repo = repo.upgraded_from_v8();
    repo.comment_on(&legacy, 2_000);

    repo.edit("edited again");
    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

/// The thread is on HEAD's parent, because the index matches HEAD's own tree and a snapshot
/// there would read current too.
#[test]
fn a_thread_on_a_real_commit_never_goes_stale() {
    let repo = ReviewRepo::over(
        TestContext::builder()
            .with_file("a.txt", "one")
            .with_commit("c1")
            .with_file("a.txt", "two")
            .with_commit("c2")
            .build(),
    );
    let git = repo.ctx.repo();
    let parent = git.revparse_single("HEAD~1").unwrap().id().to_string();
    repo.comment_on(&parent, 1_000);
    let repo = repo.upgraded_from_v8();

    repo.recompute_stale();

    assert!(!repo.only_thread().stale);
}

/// The accepted cost of judging by the author, which only a commit commented on before the
/// upgrade pays.
#[test]
fn a_thread_on_a_commit_claiming_the_snapshot_author_goes_stale() {
    let repo = ReviewRepo::new();
    let impostor = snapshots::a_commit_impersonating_a_snapshot(&repo.ctx);
    repo.comment_on(&impostor, 1_000);
    let repo = repo.upgraded_from_v8();

    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

/// The excerpt is the only copy of the code left, whoever made the commit.
#[test]
fn a_thread_on_a_collected_commit_trunk_never_minted_goes_stale() {
    let repo = ReviewRepo::new();
    let rebased_away = snapshots::a_commit_off_every_branch(&repo.ctx);
    repo.comment_on(&rebased_away, 1_000);
    snapshots::collect_the_object(&repo.ctx, &rebased_away);

    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

/// Only the mint record may say an oid is Trunk's to pin, so this snapshot stays unpinned.
/// That is an accepted cost, and a change that pins it reverses the decision.
#[test]
fn a_submit_after_the_upgrade_does_not_pin_a_snapshot_only_a_draft_named() {
    let repo = ReviewRepo::new();
    let legacy = unrecorded_snapshot(&repo);
    save_a_draft_on(&repo, &legacy);
    let repo = repo.upgraded_from_v8();

    repo.comment_on(&legacy, 2_000);

    assert_eq!(repo.pins(), NO_PINS);
}

/// A v8 store names its two current snapshots, which the upgrade copies into the mint
/// record, whether or not a thread or a draft names them too.
mod when_the_snapshot_was_current {
    use super::*;

    #[test]
    fn a_thread_submitted_on_it_after_the_upgrade_goes_stale() {
        let repo = ReviewRepo::new();
        let in_flight = repo.snapshot("edited", 1_000);
        let repo = repo.upgraded_from_v8();
        repo.comment_on(&in_flight, 2_000);

        repo.edit("edited again");
        repo.recompute_stale();

        assert!(repo.only_thread().stale);
    }

    #[test]
    fn a_thread_submitted_on_the_staged_one_after_the_upgrade_goes_stale() {
        let repo = ReviewRepo::new();
        repo.edit("staged");
        repo.stage();
        let in_flight = repo.snapshot_kind(SnapshotKind::Index, 1_000);
        let repo = repo.upgraded_from_v8();
        repo.comment_on(&in_flight, 2_000);

        repo.edit("staged again");
        repo.stage();
        repo.recompute_stale();

        assert!(repo.only_thread().stale);
    }

    #[test]
    fn a_submit_after_the_upgrade_restores_its_lost_pin() {
        let repo = ReviewRepo::new();
        let pointer = repo.snapshot("edited", 1_000);
        let repo = repo.upgraded_from_v8();
        repo.delete_ref(&pointer);
        repo.sweep(SWEEP_NOW);

        repo.comment_on(&pointer, SWEEP_NOW);

        assert_eq!(repo.pins(), [pointer]);
    }
}
