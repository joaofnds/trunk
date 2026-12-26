use crate::reviewdb::drafts::{self, Draft};
use crate::snapshot::{self, SnapshotKind};
use trunk_git::commit_id::CommitId;

use crate::reviewdb::tests::fixtures::anchored_threads::SWEEP_NOW;
use crate::reviewdb::tests::fixtures::comments::draft;
use crate::reviewdb::tests::fixtures::objects;
use crate::reviewdb::tests::fixtures::snapshots::NO_PINS;
use crate::test_context::TestContext;
use crate::test_review::ReviewRepo;

fn unrecorded_snapshot(repo: &ReviewRepo) -> CommitId {
    repo.edit("edited");

    snapshot::current(&repo.ctx.repo(), SnapshotKind::Workdir, None)
        .unwrap()
        .into()
}

fn save_a_draft_on(repo: &ReviewRepo, oid: CommitId) {
    let drafted = Draft {
        commit_oid: Some(oid),
        ..draft("half typed")
    };
    drafts::autosave(&repo.store, &repo.canonical, &drafted, 1_000).unwrap();
}

#[test]
fn a_thread_on_a_snapshot_goes_stale() {
    let repo = ReviewRepo::new();
    let legacy = unrecorded_snapshot(&repo);
    repo.comment_on(legacy, 1_000);
    let repo = repo.upgraded_from_v8();

    repo.edit("edited again");
    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

#[test]
fn a_draft_on_a_snapshot_goes_stale_once_submitted() {
    let repo = ReviewRepo::new();
    let legacy = unrecorded_snapshot(&repo);
    save_a_draft_on(&repo, legacy);
    let repo = repo.upgraded_from_v8();
    repo.comment_on(legacy, 2_000);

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
    let parent = git.revparse_single("HEAD~1").unwrap().id().into();
    repo.comment_on(parent, 1_000);
    let repo = repo.upgraded_from_v8();

    repo.recompute_stale();

    assert!(!repo.only_thread().stale);
}

#[test]
fn a_thread_on_a_commit_claiming_the_snapshot_author_goes_stale() {
    let repo = ReviewRepo::new();
    let impostor = objects::a_commit_impersonating_a_snapshot(&repo.ctx);
    repo.comment_on(impostor, 1_000);
    let repo = repo.upgraded_from_v8();

    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

#[test]
fn a_thread_on_a_collected_commit_trunk_never_minted_goes_stale() {
    let repo = ReviewRepo::new();
    let rebased_away = objects::a_commit_off_every_branch(&repo.ctx);
    repo.comment_on(rebased_away, 1_000);
    objects::collect_the_object(&repo.ctx, rebased_away);

    repo.recompute_stale();

    assert!(repo.only_thread().stale);
}

#[test]
fn a_submit_after_the_upgrade_does_not_pin_a_snapshot_only_a_draft_named() {
    let repo = ReviewRepo::new();
    let legacy = unrecorded_snapshot(&repo);
    save_a_draft_on(&repo, legacy);
    let repo = repo.upgraded_from_v8();

    repo.comment_on(legacy, 2_000);

    assert_eq!(repo.pins(), NO_PINS);
}

mod when_the_snapshot_was_current {
    use super::*;

    #[test]
    fn a_thread_submitted_on_it_after_the_upgrade_goes_stale() {
        let repo = ReviewRepo::new();
        let in_flight = repo.snapshot("edited", 1_000);
        let repo = repo.upgraded_from_v8();
        repo.comment_on(in_flight, 2_000);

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
        repo.comment_on(in_flight, 2_000);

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
        repo.delete_ref(pointer);
        repo.sweep(SWEEP_NOW);

        repo.comment_on(pointer, SWEEP_NOW);

        assert_eq!(repo.pins(), [pointer]);
    }
}
