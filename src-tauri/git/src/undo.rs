//! Which commit Undo takes back and Redo restores, and when each may. The caller runs the
//! soft reset itself, under [`UNDO_ACTION`] or [`REDO_ACTION`].

use git2::{Commit, Reflog, Repository};

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::repository::head_if_still;

/// What HEAD's log calls an undo's reset and a redo's, so that a later undo can tell them
/// from a reset of the user's own.
pub const UNDO_ACTION: &str = "trunk undo";
pub const REDO_ACTION: &str = "trunk redo";

/// The commit an undo takes back, and its parent, where HEAD lands. That parent is the only
/// position a redo of the commit belongs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Undo {
    pub undone: CommitId,
    pub lands_on: CommitId,
}

impl Undo {
    /// The undo of the commit HEAD is on, which is `expected_head`, the one the user
    /// pressed Undo on.
    ///
    /// # Errors
    ///
    /// Returns `undo_stale` when HEAD is no longer `expected_head`, `nothing_to_undo` for
    /// the initial commit or a HEAD that last moved by something other than a commit,
    /// `merge_commit` for a merge, and the git error when HEAD or its log will not read.
    pub fn of_head(repo: &Repository, expected_head: CommitId) -> Result<Self, TrunkError> {
        let Some(head) = head_if_still(repo, expected_head)? else {
            return Err(TrunkError::new(
                Code::UndoStale,
                "HEAD is no longer the commit Undo was pressed on, so nothing was undone",
            ));
        };

        match head.parent_count() {
            0 => Err(TrunkError::new(
                Code::NothingToUndo,
                "Cannot undo the initial commit",
            )),
            1 if !made_by_a_commit(repo, &head)? => Err(TrunkError::new(
                Code::NothingToUndo,
                "HEAD last moved by something other than a commit, so there is nothing to undo",
            )),
            1 => Ok(Self {
                undone: head.id().into(),
                lands_on: head.parent_id(0)?.into(),
            }),
            _ => Err(TrunkError::new(
                Code::MergeCommit,
                "Cannot undo a merge commit",
            )),
        }
    }
}

/// Whether HEAD is on a commit an undo would take back.
///
/// # Errors
///
/// Returns the git error when HEAD's log will not read. An unborn or unreadable HEAD is not
/// an error: it answers false.
pub fn is_available(repo: &Repository) -> Result<bool, TrunkError> {
    let Ok(head) = repo.head().and_then(|head| head.peel_to_commit()) else {
        return Ok(false);
    };

    Ok(head.parent_count() == 1 && made_by_a_commit(repo, &head)?)
}

/// Refuses a redo of `undo` unless HEAD is still where the undo left it.
///
/// An undo from here took back a commit whose one parent is HEAD. Restoring any other
/// commit would move the branch to history the user never made on it.
///
/// # Errors
///
/// Returns `redo_stale` when HEAD has moved since the undo or the undone commit's one
/// parent is not HEAD, `redo_missing` when that commit is not in the repository, and the
/// git error when HEAD or the commit will not read.
pub fn check_redo(repo: &Repository, undo: Undo) -> Result<(), TrunkError> {
    if head_if_still(repo, undo.lands_on)?.is_none() {
        return Err(TrunkError::new(
            Code::RedoStale,
            "HEAD has moved since the undo; refusing to redo onto unrelated history",
        ));
    }

    let undone = repo.find_commit(undo.undone.oid()).map_err(|error| {
        if error.code() == git2::ErrorCode::NotFound {
            return TrunkError::new(
                Code::RedoMissing,
                "The commit this redo restores is no longer in the repository",
            );
        }

        error.into()
    })?;
    if !undone.parent_ids().eq([undo.lands_on.oid()]) {
        return Err(TrunkError::new(
            Code::RedoStale,
            "This redo names no commit made on top of HEAD",
        ));
    }

    Ok(())
}

/// Whether `head` was made by a commit since HEAD last moved any other way. Trunk's own
/// undo and redo are steps through those commits, and a reset that left HEAD where it was,
/// as a stash or an unstaging reset is, moved nothing, nor did a rename of the checked-out
/// branch, so the walk passes over them all. A checkout that stays on the commit still
/// moves HEAD to another branch, so it is not one.
fn made_by_a_commit(repo: &Repository, head: &Commit<'_>) -> Result<bool, TrunkError> {
    let reflog = repo.reflog("HEAD")?;
    for (index, entry) in reflog.iter().enumerate() {
        let message = entry.message_bytes().unwrap_or_default();
        if message.starts_with(UNDO_ACTION.as_bytes())
            || message.starts_with(REDO_ACTION.as_bytes())
            || message.starts_with(b"Branch: renamed ")
            || (moves_nothing_in_place(message) && left_head_in_place(&reflog, index))
        {
            continue;
        }

        if !message.starts_with(b"commit: ") {
            return Ok(false);
        }

        if entry.id_new() == head.id() {
            return Ok(true);
        }
    }

    Ok(false)
}

/// A reset moves nothing when it leaves HEAD in place, and neither does libgit2's rename
/// of the checked-out branch, which it logs with no message. Git logs its own rename as
/// `Branch: renamed`, in two entries through a zero id, so the walk names that one apart.
fn moves_nothing_in_place(message: &[u8]) -> bool {
    message.is_empty() || message.starts_with(b"reset: ")
}

/// Whether the entry at `index` left HEAD on the commit the entry before it left HEAD on.
/// The older entry says where that was, since libgit2 logs a rename's old position as zero.
fn left_head_in_place(reflog: &Reflog, index: usize) -> bool {
    let Some(entry) = reflog.get(index) else {
        return false;
    };

    let before = reflog
        .get(index + 1)
        .map_or_else(|| entry.id_old(), |older| older.id_new());
    before == entry.id_new()
}

#[cfg(test)]
mod tests;
