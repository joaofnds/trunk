use git2::Repository;

use crate::error::Code;
use crate::test_repo::head_commit;
use crate::undo::{Undo, check_redo};

pub(super) fn undo_refusal(repo: &Repository) -> Code {
    Undo::of_head(repo, head_commit(repo).into())
        .unwrap_err()
        .code
}

pub(super) fn redo_refusal(repo: &Repository, undo: Undo) -> Code {
    check_redo(repo, undo).unwrap_err().code
}
