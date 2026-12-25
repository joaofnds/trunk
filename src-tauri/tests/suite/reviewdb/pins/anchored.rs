use crate::common::rendered_threads::rendered_threads;
use trunk_git::commit_id::CommitId;
use trunk_review::submission::submit;
use trunk_review::target::Target;

use crate::common::snapshots;
use crate::reviewdb::fixtures::anchored_threads::SWEEP_NOW;
use crate::reviewdb::fixtures::comments::submission;
use crate::reviewdb::fixtures::review_repo::{NO_PINS, ReviewRepo};

#[test]
fn a_pin_survives_supersession_while_a_thread_anchors_to_it() {
    let repo = ReviewRepo::new();
    let anchored = repo.snapshot("edit 1", 1_000);
    repo.comment_on(anchored, 1_000);

    repo.snapshot("edit 2", 1_001);

    assert!(repo.is_pinned(anchored));
}

/// Git collects an unpinned commit, and the thread's diff then has nothing to show.
#[test]
fn the_sweep_never_reclaims_an_anchored_snapshot() {
    let repo = ReviewRepo::new();
    let anchored = repo.snapshot("commented", 1_000);
    repo.comment_on(anchored, 1_000);
    repo.snapshot("moved on", 1_001);

    repo.sweep(SWEEP_NOW);
    repo.collect_garbage();

    assert!(repo.has_commit(anchored));
}

/// Handing the snapshot out and storing the comment are two calls, so anything may happen
/// between them.
mod when_a_comment_is_still_being_written {
    use super::*;

    #[test]
    fn superseding_its_snapshot_keeps_the_pin() {
        let repo = ReviewRepo::new();
        let in_flight = repo.snapshot("edit 1", 1_000);

        repo.snapshot("edit 2", 1_001);
        repo.comment_on(in_flight, 1_002);

        assert!(repo.is_pinned(in_flight));
    }

    #[test]
    fn superseding_its_snapshot_keeps_the_commit_from_gc() {
        let repo = ReviewRepo::new();
        let in_flight = repo.snapshot("edit 1", 1_000);

        repo.snapshot("edit 2", 1_001);
        repo.comment_on(in_flight, 1_002);
        repo.collect_garbage();

        assert!(repo.has_commit(in_flight));
    }

    #[test]
    fn it_lands_between_two_sweeps_and_keeps_its_pin() {
        let repo = ReviewRepo::new();
        let in_flight = repo.snapshot("edit 1", 1_000);
        repo.snapshot("edit 2", 1_001);

        repo.sweep(1_002);
        repo.comment_on(in_flight, 1_003);
        repo.sweep(SWEEP_NOW);

        assert!(repo.is_pinned(in_flight));
    }

    #[test]
    fn it_lands_after_two_sweeps_and_keeps_its_pin() {
        let repo = ReviewRepo::new();
        let in_flight = repo.snapshot("edit 1", 1_000);
        repo.snapshot("edit 2", 1_001);

        repo.sweep(1_002);
        repo.sweep(1_003);
        repo.comment_on(in_flight, 2_002);

        assert!(repo.is_pinned(in_flight));
    }

    /// Undoing an edit hands out a snapshot whose earlier thread is gone, which on its own
    /// makes a pin collectable.
    #[test]
    fn a_sweep_keeps_the_pin_of_a_snapshot_handed_out_again() {
        let repo = ReviewRepo::new();
        let snapshot = repo.snapshot_with_a_deleted_thread("state A", 1_000);
        repo.snapshot("state B", 1_001);
        repo.snapshot("state A", 1_002);

        repo.snapshot("state C", 1_003);
        repo.sweep(1_004);

        assert!(repo.is_pinned(snapshot));
    }

    #[test]
    fn a_snapshot_handed_out_again_gets_a_grace_window_of_its_own() {
        let repo = ReviewRepo::new();
        let snapshot = repo.snapshot("state A", 1_000);
        repo.snapshot("state B", 1_001);
        repo.snapshot("state A", SWEEP_NOW);

        repo.snapshot("state C", SWEEP_NOW + 1);
        repo.sweep(SWEEP_NOW + 2);

        assert!(repo.is_pinned(snapshot));
    }
}

/// A machine that slept with the composer open sends the comment after its pin is gone.
mod when_a_comment_outlives_the_grace_window {
    use super::*;

    #[test]
    fn it_restores_the_pin_its_commit_needs() {
        let repo = ReviewRepo::new();
        let stale = repo.snapshot("edit 1", 1_000);
        repo.snapshot("edit 2", 1_001);
        repo.sweep(SWEEP_NOW);

        repo.comment_on(stale, SWEEP_NOW + 1);
        repo.collect_garbage();

        assert!(repo.has_commit(stale));
    }

    /// The thread is stored before its pin is repaired, so a failure would say the comment
    /// was lost while the store holds it, and invite sending it twice.
    #[test]
    fn it_is_kept_even_where_gc_took_its_commit() {
        let repo = ReviewRepo::new();
        let stale = repo.snapshot("edit 1", 1_000);
        repo.snapshot("edit 2", 1_001);
        repo.sweep(SWEEP_NOW);
        repo.collect_garbage();

        repo.comment_on(stale, SWEEP_NOW + 1);

        let threads = rendered_threads(&repo.store, &repo.canonical, None).unwrap();
        assert_eq!(threads.len(), 1);
    }
}

/// The keepalive refs answer whether a commit is a snapshot Trunk made, so no other commit
/// may take one.
mod when_the_commit_is_not_a_snapshot {
    use super::*;

    fn head(repo: &ReviewRepo) -> CommitId {
        let git = repo.ctx.repo();
        let head = git.head().unwrap().peel_to_commit().unwrap();
        head.id().into()
    }

    #[test]
    fn a_comment_on_its_lines_pins_nothing() {
        let repo = ReviewRepo::new();

        repo.comment_on(head(&repo), 1_000);

        assert_eq!(repo.pins(), NO_PINS);
    }

    #[test]
    fn a_note_on_the_whole_commit_pins_nothing() {
        let repo = ReviewRepo::new();
        let mut note = submission("a note on the commit itself");
        note.target = Target::Commit(head(&repo));

        submit(&repo.store, &repo.canonical, note, 1_000).unwrap();

        assert_eq!(repo.pins(), NO_PINS);
    }

    #[test]
    fn a_comment_on_one_claiming_the_snapshot_author_pins_nothing() {
        let repo = ReviewRepo::new();
        let impostor = snapshots::a_commit_impersonating_a_snapshot(&repo.ctx);

        repo.comment_on(impostor, 1_000);

        assert_eq!(repo.pins(), NO_PINS);
    }
}
