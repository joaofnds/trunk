mod head_moves;
mod offering;
mod refusals;
mod running;
mod undos;

use super::*;
use crate::test_repo::{commit_files, fixture};
use head_moves::{loose_commit, move_head, stay_in_place};
use undos::{undone, with_a_commit_to_undo};

const GONE: &str = "0123456789abcdef0123456789abcdef01234567";

mod undo {
    use super::refusals::undo_refusal;
    use super::*;

    #[test]
    fn takes_back_the_commit_head_is_on_and_lands_on_its_parent() {
        let (_dir, repo, undo) = with_a_commit_to_undo();

        let planned = Undo::of_head(&repo, undo.undone).unwrap();

        assert_eq!(planned, undo);
    }

    #[test]
    fn refuses_a_head_that_moved_since_it_was_pressed() {
        let (_dir, repo, undo) = with_a_commit_to_undo();

        let error = Undo::of_head(&repo, undo.lands_on).unwrap_err();

        assert_eq!(error.code, Code::UndoStale);
    }

    #[test]
    fn refuses_the_initial_commit() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("base\n"))]);

        assert_eq!(undo_refusal(&repo), Code::NothingToUndo);
        assert!(commit_to_undo(&repo).unwrap().is_none());
    }

    #[test]
    fn refuses_a_merge() {
        let (_dir, repo, undo) = with_a_commit_to_undo();
        let merge = loose_commit(&repo, &[undo.lands_on.oid(), undo.undone.oid()]);
        move_head(&repo, merge.oid(), "commit: merged by hand");

        assert_eq!(undo_refusal(&repo), Code::MergeCommit);
        assert!(commit_to_undo(&repo).unwrap().is_none());
    }

    #[test]
    fn is_not_available_before_the_first_commit() {
        let (_dir, repo) = fixture();

        assert!(commit_to_undo(&repo).unwrap().is_none());
    }

    #[test]
    fn passes_over_an_undo_and_a_redo_of_the_commit() {
        let (_dir, repo, undo) = undone();
        move_head(&repo, undo.undone.oid(), REDO_ACTION);

        assert!(commit_to_undo(&repo).unwrap().is_some());
    }

    #[test]
    fn passes_over_a_reset_that_left_head_in_place() {
        let (_dir, repo, _undo) = with_a_commit_to_undo();
        stay_in_place(&repo, "reset: moving to HEAD");

        assert!(commit_to_undo(&repo).unwrap().is_some());
    }

    #[test]
    fn refuses_a_commit_a_reset_moved_head_to() {
        let (_dir, repo, undo) = with_a_commit_to_undo();
        commit_files(&repo, &[("f", Some("changed again\n"))]);
        move_head(&repo, undo.undone.oid(), "reset: moving to HEAD~1");

        assert_eq!(undo_refusal(&repo), Code::NothingToUndo);
        assert!(commit_to_undo(&repo).unwrap().is_none());
    }
}

mod redo {
    use super::refusals::redo_refusal;
    use super::*;

    #[test]
    fn is_allowed_where_the_undo_left_head() {
        let (_dir, repo, undo) = undone();

        check_redo(&repo, undo).unwrap();
    }

    #[test]
    fn refuses_once_head_moved() {
        let (_dir, repo, undo) = undone();
        let elsewhere = loose_commit(&repo, &[undo.lands_on.oid()]);
        move_head(&repo, elsewhere.oid(), "reset: moving to elsewhere");

        assert_eq!(redo_refusal(&repo, undo), Code::RedoStale);
    }

    #[test]
    fn refuses_a_commit_whose_parent_is_not_head() {
        let (_dir, repo, undo) = undone();
        let grandchild = loose_commit(&repo, &[undo.undone.oid()]);

        let undo = Undo {
            undone: grandchild,
            ..undo
        };

        assert_eq!(redo_refusal(&repo, undo), Code::RedoStale);
    }

    #[test]
    fn refuses_a_merge_whose_first_parent_is_head() {
        let (_dir, repo, undo) = undone();
        let merge = loose_commit(&repo, &[undo.lands_on.oid(), undo.undone.oid()]);

        let undo = Undo {
            undone: merge,
            ..undo
        };

        assert_eq!(redo_refusal(&repo, undo), Code::RedoStale);
    }

    #[test]
    fn reports_a_commit_the_repository_no_longer_has() {
        let (_dir, repo, undo) = undone();

        let undo = Undo {
            undone: GONE.parse().unwrap(),
            ..undo
        };

        assert_eq!(redo_refusal(&repo, undo), Code::RedoMissing);
    }

    #[test]
    fn reports_an_oid_that_names_no_commit() {
        let (_dir, repo, undo) = undone();

        let undo = Undo {
            undone: repo.blob(b"not a commit\n").unwrap().into(),
            ..undo
        };

        assert_eq!(redo_refusal(&repo, undo), Code::RedoMissing);
    }
}
