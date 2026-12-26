use git2::Repository;
use tempfile::TempDir;

use super::head_moves::move_head;
use crate::test_repo::{commit_files, fixture, head_commit};
use crate::undo::{UNDO_ACTION, Undo};

pub(super) fn with_a_commit_to_undo() -> (TempDir, Repository, Undo) {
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

pub(super) fn undone() -> (TempDir, Repository, Undo) {
    let (dir, repo, undo) = with_a_commit_to_undo();
    move_head(&repo, undo.lands_on.oid(), UNDO_ACTION);

    (dir, repo, undo)
}
