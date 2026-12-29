use git2::{Commit, Reflog, Repository};
use serde::Serialize;
use ts_rs::TS;

use crate::commit;
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, run};
use crate::operation::mid_operation::{is_mid_operation, refuse_mid_operation};
use crate::{head, write_gate};

/// A later undo tells these from a reset of the user's own by this name in HEAD's log.
const UNDO_ACTION: &str = "trunk undo";
const REDO_ACTION: &str = "trunk redo";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Undo {
    pub undone: CommitId,
    pub lands_on: CommitId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct CommitToUndo {
    pub summary: String,
}

/// # Errors
///
/// Returns `op_in_progress_local` in the middle of an operation or over conflicted files,
/// `undo_stale` when HEAD is no longer `expected_head`, the commit the user pressed Undo on,
/// `nothing_to_undo` for the initial commit or a HEAD that last moved by something
/// other than a commit, `merge_commit` for a merge, `undo_error` carrying git's own message
/// when the reset fails, and the git error when HEAD or its log will not read.
pub fn undo(
    repo: &Repository,
    expected_head: CommitId,
    users_git: UsersGit,
) -> Result<Undo, TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        refuse_mid_operation(repo, "undoing a commit")?;

        // Read under the hold: an undo queued behind a pull or a commit would otherwise
        // take back the commit that landed meanwhile, not the one the user pressed Undo on.
        let undo = Undo::of_head(repo, expected_head)?;
        run(
            users_git(repo)
                .env("GIT_REFLOG_ACTION", UNDO_ACTION)
                .args(["reset", "--soft", "HEAD~1"]),
            Code::UndoError,
        )?;

        Ok(undo)
    })
}

/// # Errors
///
/// Returns `op_in_progress_local` in the middle of an operation or over conflicted files,
/// `redo_stale` when HEAD has moved since the undo or the undone commit's one parent
/// is not HEAD, `redo_missing` when that commit is not in the repository, `redo_error` when
/// the reset fails, and the git error when HEAD or the commit will not read.
pub fn redo(repo: &Repository, undo: Undo, users_git: UsersGit) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        refuse_mid_operation(repo, "redoing a commit")?;
        check_redo(repo, undo)?;

        // The `--` keeps a file named like the oid from being read as a path.
        run(
            users_git(repo).env("GIT_REFLOG_ACTION", REDO_ACTION).args([
                "reset",
                "--soft",
                &undo.undone.to_string(),
                "--",
            ]),
            Code::RedoError,
        )
    })
}

impl Undo {
    fn of_head(repo: &Repository, expected_head: CommitId) -> Result<Self, TrunkError> {
        let Some(head) = head::commit_if_still(repo, expected_head)? else {
            return Err(TrunkError::new(
                Code::UndoStale,
                "HEAD is no longer the commit to undo, so nothing was undone",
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

/// # Errors
///
/// Returns the git error when HEAD's log or the index will not read. An unborn or unreadable
/// HEAD is not an error: it answers none.
pub fn commit_to_undo(repo: &Repository) -> Result<Option<CommitToUndo>, TrunkError> {
    if is_mid_operation(repo)? {
        return Ok(None);
    }

    let Ok(head) = repo.head().and_then(|head| head.peel_to_commit()) else {
        return Ok(None);
    };

    if head.parent_count() != 1 || !made_by_a_commit(repo, &head)? {
        return Ok(None);
    }

    Ok(Some(CommitToUndo {
        summary: commit::summary(&head),
    }))
}

/// An undo from here took back a commit whose one parent is HEAD. Restoring any other
/// commit would move the branch to history the user never made on it.
fn check_redo(repo: &Repository, undo: Undo) -> Result<(), TrunkError> {
    if head::commit_if_still(repo, undo.lands_on)?.is_none() {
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

/// Trunk's own undo and redo are steps through those commits, and a reset that left HEAD
/// where it was, as a stash or an unstaging reset is, moved nothing, nor did a rename of
/// the checked-out branch, so the walk passes over them all. A checkout that stays on the
/// commit still moves HEAD to another branch, so it is not one.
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

/// The older entry says where that was, since libgit2 logs a rename's old position as
/// zero.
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
