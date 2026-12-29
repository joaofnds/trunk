//! What becomes of a comment on uncommitted work once a later comment takes a snapshot of
//! files that changed since.

mod commented_line;

use trunk_git::test_repo::delete_loose_object;

use crate::anchor::Anchor;
use crate::reviewdb::tests::fixtures::anchored_threads::{
    SWEEP_NOW, a_thread_on_an_index_snapshot, a_thread_on_the_uncommitted_changes_as_a_whole,
};
use crate::snapshot::SnapshotKind;
use crate::target::{Scope, Target};
use crate::test_context::TestContext;
use crate::test_review::{Comment, ReviewRepo, diff_lines, lines_of};
use commented_line::{
    a_thread_on, a_thread_on_the_changed_line, a_thread_written_over, commit_and_edit_another_file,
    the_replaced_line,
};

const COMMITTED: &str = "one\ntwo\nthree\nfour\n";
const EDITED: &str = "one\ntwo\nTHREE\nfour\n";
const EDITED_ABOVE: &str = "zero\none\ntwo\nTHREE\nfour\n";
const EDITED_AGAIN: &str = "one\ntwo\n3\nfour\n";
const EDITED_TWICE: &str = "ONE\ntwo\nTHREE\nfour\n";
const COMMITTED_THE_FIRST_LINE: &str = "ONE\ntwo\nthree\nfour\n";
const BINARY: &str = "one\ntwo\n\0\nfour\n";

mod when_only_another_file_changed {
    use super::*;

    #[test]
    fn the_thread_moves_to_the_newer_snapshot() {
        let (repo, _) = a_thread_on_the_changed_line();
        repo.edit_file("b.txt", "edited");

        let newer = repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        let moved = diff_lines(newer, lines_of("a.txt", 3..=3));
        assert_eq!(repo.only_thread().target, moved);
    }

    #[test]
    fn a_thread_on_a_replaced_line_moves_with_it() {
        let (repo, _) = a_thread_on(the_replaced_line());
        repo.edit_file("b.txt", "edited");

        let newer = repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        let moved = diff_lines(newer, the_replaced_line());
        assert_eq!(repo.only_thread().target, moved);
    }

    #[test]
    fn a_thread_marked_stale_before_is_fresh_again() {
        let (repo, _) = a_thread_on_the_changed_line();
        repo.mark_stale(&repo.only_thread().id);
        repo.edit_file("b.txt", "edited");

        repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        assert!(!repo.only_thread().stale);
    }

    #[test]
    fn the_move_leaves_no_trace_in_the_threads_timeline() {
        let (repo, _) = a_thread_on_the_changed_line();
        repo.edit_file("b.txt", "edited");

        repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        assert_eq!(repo.threads().remove(0).follows, []);
    }

    #[test]
    fn the_snapshot_it_left_is_swept() {
        let (repo, left) = a_thread_on_the_changed_line();
        repo.edit_file("b.txt", "edited");
        let newer = repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        repo.sweep(SWEEP_NOW);

        assert!(!repo.is_pinned(left));
        assert!(repo.is_pinned(newer));
    }

    #[test]
    fn a_thread_on_what_was_staged_stays_on_the_indexs_snapshot() {
        let repo = a_thread_on_an_index_snapshot();
        let staged = repo.latest_snapshots().index_snapshot;
        repo.edit_file("b.txt", "edited");

        repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        assert_eq!(repo.only_thread().target.commit(), staged);
    }

    #[test]
    fn a_thread_on_the_changes_as_a_whole_stays() {
        let repo = a_thread_on_the_uncommitted_changes_as_a_whole();
        let written_on = repo.only_thread().target;
        repo.edit_file("b.txt", "edited");

        repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        assert_eq!(repo.only_thread().target, written_on);
    }
}

mod when_its_own_file_changed {
    use super::*;

    #[test]
    fn a_thread_whose_lines_moved_down_moves_with_them() {
        let (repo, _) = a_thread_on_the_changed_line();

        let newer = repo.snapshot(EDITED_ABOVE, 1_001);

        let moved = diff_lines(newer, lines_of("a.txt", 4..=4));
        assert_eq!(repo.only_thread().target, moved);
    }

    #[test]
    fn a_thread_whose_lines_were_edited_stays() {
        let (repo, snapshot) = a_thread_on_the_changed_line();

        repo.snapshot(EDITED_AGAIN, 1_001);

        assert_eq!(repo.only_thread().target.commit(), Some(snapshot));
    }

    #[test]
    fn a_thread_beside_the_edited_line_moves() {
        let (repo, _) = a_thread_on(lines_of("a.txt", 1..=1));

        let newer = repo.snapshot(EDITED_AGAIN, 1_001);

        let moved = diff_lines(newer, lines_of("a.txt", 1..=1));
        assert_eq!(repo.only_thread().target, moved);
    }

    #[test]
    fn a_thread_that_stayed_moves_once_its_lines_are_back() {
        let (repo, _) = a_thread_on_the_changed_line();
        repo.snapshot(EDITED_AGAIN, 1_001);
        repo.edit_file("b.txt", "edited");

        let newest = repo.snapshot(EDITED, 1_002);

        let moved = diff_lines(newest, lines_of("a.txt", 3..=3));
        assert_eq!(repo.only_thread().target, moved);
    }

    #[test]
    fn a_thread_stays_once_the_file_reads_as_binary() {
        let (repo, snapshot) = a_thread_on_the_changed_line();

        repo.snapshot(BINARY, 1_001);

        assert_eq!(repo.only_thread().target.commit(), Some(snapshot));
    }

    #[test]
    fn a_thread_on_a_line_still_replaced_moves() {
        let (repo, _) = a_thread_on(the_replaced_line());

        let newer = repo.snapshot(EDITED_ABOVE, 1_001);

        let moved = diff_lines(newer, the_replaced_line());
        assert_eq!(repo.only_thread().target, moved);
    }

    #[test]
    fn a_thread_on_a_replaced_line_stays_once_the_line_is_back() {
        let (repo, snapshot) = a_thread_on(the_replaced_line());

        repo.snapshot(COMMITTED, 1_001);

        assert_eq!(repo.only_thread().target.commit(), Some(snapshot));
    }

    #[test]
    fn a_thread_on_the_whole_file_stays() {
        let repo = ReviewRepo::holding(COMMITTED);
        let snapshot = repo.snapshot(EDITED, 1_000);
        let whole_file = Target::Diff {
            anchor: Anchor {
                commit_oid: snapshot,
                lines: lines_of("a.txt", 1..=4),
            },
            scope: Scope::WholeFile,
        };
        repo.submit(Comment::saying("split this").on(whole_file.clone()), 1_000);

        repo.snapshot(EDITED_ABOVE, 1_001);

        assert_eq!(repo.only_thread().target, whole_file);
    }
}

mod when_part_of_its_file_was_committed {
    use super::*;

    #[test]
    fn a_thread_on_a_line_left_uncommitted_moves() {
        let (repo, _) = a_thread_written_over(EDITED_TWICE, lines_of("a.txt", 3..=3));
        commit_and_edit_another_file(&repo, COMMITTED_THE_FIRST_LINE);

        let newer = repo.snapshot(EDITED_TWICE, 1_001);

        let moved = diff_lines(newer, lines_of("a.txt", 3..=3));
        assert_eq!(repo.only_thread().target, moved);
    }

    #[test]
    fn a_thread_on_a_committed_line_stays_beside_the_change() {
        let (repo, snapshot) = a_thread_written_over(EDITED_TWICE, lines_of("a.txt", 1..=1));
        commit_and_edit_another_file(&repo, COMMITTED_THE_FIRST_LINE);

        repo.snapshot(EDITED_TWICE, 1_001);

        assert_eq!(repo.only_thread().target.commit(), Some(snapshot));
    }

    #[test]
    fn a_thread_on_a_replaced_line_left_uncommitted_moves() {
        let (repo, _) = a_thread_written_over(EDITED_TWICE, the_replaced_line());
        commit_and_edit_another_file(&repo, COMMITTED_THE_FIRST_LINE);

        let newer = repo.snapshot(EDITED_TWICE, 1_001);

        let moved = diff_lines(newer, the_replaced_line());
        assert_eq!(repo.only_thread().target, moved);
    }
}

#[test]
fn a_thread_on_a_commit_titled_like_a_snapshot_stays() {
    let repo = ReviewRepo::over(
        TestContext::builder()
            .with_file("a.txt", COMMITTED)
            .with_commit("c1")
            .with_file("a.txt", EDITED)
            .with_commit("Uncommitted changes")
            .build(),
    );
    let titled = repo.context.id_of("HEAD");
    repo.comment_on(titled, 1_000);

    repo.snapshot(EDITED_ABOVE, 1_001);

    assert_eq!(repo.only_thread().target.commit(), Some(titled));
}

#[test]
fn an_older_snapshot_that_will_not_read_leaves_its_thread_and_the_new_one_in_place() {
    let (repo, unreadable) = a_thread_on_the_changed_line();
    let tree = repo
        .context
        .repo()
        .find_commit(unreadable.oid())
        .unwrap()
        .tree_id();
    delete_loose_object(&repo.context.repo(), tree);
    repo.edit_file("b.txt", "edited");

    let newer = repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

    assert_eq!(repo.latest_snapshots().working_tree_snapshot, Some(newer));
    assert_eq!(repo.only_thread().target.commit(), Some(unreadable));
}

mod when_all_of_its_file_was_committed {
    use super::*;

    #[test]
    fn a_thread_on_a_changed_line_stays_beside_the_change() {
        let (repo, snapshot) = a_thread_on_the_changed_line();
        commit_and_edit_another_file(&repo, EDITED);

        repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        assert_eq!(repo.only_thread().target.commit(), Some(snapshot));
    }

    #[test]
    fn a_thread_on_a_line_beside_the_change_stays_too() {
        let (repo, snapshot) = a_thread_on(lines_of("a.txt", 1..=1));
        commit_and_edit_another_file(&repo, EDITED);

        repo.snapshot_kind(SnapshotKind::Workdir, 1_001);

        assert_eq!(repo.only_thread().target.commit(), Some(snapshot));
    }
}
