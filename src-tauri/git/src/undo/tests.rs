use git2::{Oid, Repository};
use tempfile::TempDir;

use super::*;
use crate::test_repo::{commit_files, fixture, head_commit};

const GONE: &str = "0123456789abcdef0123456789abcdef01234567";

/// A base commit with one commit made on it.
fn two_commits() -> (TempDir, Repository, Undo) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("f", Some("base\n"))]);
    let base = head_commit(&repo);
    commit_files(&repo, &[("f", Some("changed\n"))]);
    let undo = Undo {
        undone: head_commit(&repo).into(),
        lands_on: base.into(),
    };

    (dir, repo, undo)
}

/// As [`two_commits`], after a soft reset has taken the second one back.
fn undone() -> (TempDir, Repository, Undo) {
    let (dir, repo, undo) = two_commits();
    move_head(&repo, undo.lands_on.oid(), UNDO_ACTION);

    (dir, repo, undo)
}

/// Moves HEAD's branch, as a soft reset does, under `action` in its log.
fn move_head(repo: &Repository, to: Oid, action: &str) {
    repo.head().unwrap().set_target(to, action).unwrap();
}

/// Logs `action` as git does for one that leaves HEAD where it is, which libgit2 skips.
fn stay_in_place(repo: &Repository, action: &str) {
    let mut log = repo.reflog("HEAD").unwrap();
    let head = repo.find_commit(head_commit(repo)).unwrap();
    log.append(head.id(), &head.author(), Some(action)).unwrap();
    log.write().unwrap();
}

/// A commit on `parents` that no branch points at.
fn loose_commit(repo: &Repository, parents: &[Oid]) -> CommitId {
    let parents: Vec<_> = parents
        .iter()
        .map(|&oid| repo.find_commit(oid).unwrap())
        .collect();
    let author = parents[0].author();
    repo.commit(
        None,
        &author,
        &author,
        "loose",
        &parents[0].tree().unwrap(),
        &parents.iter().collect::<Vec<_>>(),
    )
    .unwrap()
    .into()
}

mod undo {
    use super::*;

    fn refusal(repo: &Repository) -> Code {
        Undo::of_head(repo, head_commit(repo).into())
            .unwrap_err()
            .code
    }

    #[test]
    fn takes_back_the_commit_head_is_on_and_lands_on_its_parent() {
        let (_dir, repo, undo) = two_commits();

        let planned = Undo::of_head(&repo, undo.undone).unwrap();

        assert_eq!(planned, undo);
    }

    #[test]
    fn refuses_a_head_that_moved_since_it_was_pressed() {
        let (_dir, repo, undo) = two_commits();

        let error = Undo::of_head(&repo, undo.lands_on).unwrap_err();

        assert_eq!(error.code, Code::UndoStale);
    }

    #[test]
    fn refuses_the_initial_commit() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("base\n"))]);

        assert_eq!(refusal(&repo), Code::NothingToUndo);
        assert!(!is_available(&repo).unwrap());
    }

    #[test]
    fn refuses_a_merge() {
        let (_dir, repo, undo) = two_commits();
        let merge = loose_commit(&repo, &[undo.lands_on.oid(), undo.undone.oid()]);
        move_head(&repo, merge.oid(), "commit: merged by hand");

        assert_eq!(refusal(&repo), Code::MergeCommit);
        assert!(!is_available(&repo).unwrap());
    }

    #[test]
    fn is_not_available_before_the_first_commit() {
        let (_dir, repo) = fixture();

        assert!(!is_available(&repo).unwrap());
    }

    #[test]
    fn passes_over_an_undo_and_a_redo_of_the_commit() {
        let (_dir, repo, undo) = undone();
        move_head(&repo, undo.undone.oid(), REDO_ACTION);

        assert!(is_available(&repo).unwrap());
    }

    #[test]
    fn passes_over_a_reset_that_left_head_in_place() {
        let (_dir, repo, _undo) = two_commits();
        stay_in_place(&repo, "reset: moving to HEAD");

        assert!(is_available(&repo).unwrap());
    }

    #[test]
    fn refuses_a_commit_a_reset_moved_head_to() {
        let (_dir, repo, undo) = two_commits();
        commit_files(&repo, &[("f", Some("changed again\n"))]);
        move_head(&repo, undo.undone.oid(), "reset: moving to HEAD~1");

        assert_eq!(refusal(&repo), Code::NothingToUndo);
        assert!(!is_available(&repo).unwrap());
    }
}

mod redo {
    use super::*;

    fn refusal(repo: &Repository, undo: Undo) -> Code {
        check_redo(repo, undo).unwrap_err().code
    }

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

        assert_eq!(refusal(&repo, undo), Code::RedoStale);
    }

    #[test]
    fn refuses_a_commit_whose_parent_is_not_head() {
        let (_dir, repo, undo) = undone();
        let grandchild = loose_commit(&repo, &[undo.undone.oid()]);

        let undo = Undo {
            undone: grandchild,
            ..undo
        };

        assert_eq!(refusal(&repo, undo), Code::RedoStale);
    }

    #[test]
    fn refuses_a_merge_whose_first_parent_is_head() {
        let (_dir, repo, undo) = undone();
        let merge = loose_commit(&repo, &[undo.lands_on.oid(), undo.undone.oid()]);

        let undo = Undo {
            undone: merge,
            ..undo
        };

        assert_eq!(refusal(&repo, undo), Code::RedoStale);
    }

    #[test]
    fn reports_a_commit_the_repository_no_longer_has() {
        let (_dir, repo, undo) = undone();

        let undo = Undo {
            undone: GONE.parse().unwrap(),
            ..undo
        };

        assert_eq!(refusal(&repo, undo), Code::RedoMissing);
    }

    #[test]
    fn reports_an_oid_that_names_no_commit() {
        let (_dir, repo, undo) = undone();

        let undo = Undo {
            undone: repo.blob(b"not a commit\n").unwrap().into(),
            ..undo
        };

        assert_eq!(refusal(&repo, undo), Code::RedoMissing);
    }
}
