use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::undo::{REDO_ACTION, UNDO_ACTION, Undo, check_redo};
use trunk_git::write_gate;

use crate::user_git::UserGit;

/// Soft-reset HEAD by one commit, returning the commit it took back and where HEAD landed, so
/// a redo can restore that commit onto that position.
///
/// # Errors
///
/// Returns `undo_stale` when HEAD is no longer `expected_head`, the commit the user pressed
/// Undo on, `nothing_to_undo` for the initial commit or a HEAD that last moved by something
/// other than a commit, `merge_commit` for a merge, `undo_error` carrying git's own message
/// when the reset fails, and the git error when HEAD or its log will not read.
pub fn undo(repo: &git2::Repository, expected_head: CommitId) -> Result<Undo, TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        // Read under the hold: an undo queued behind a pull or a commit would otherwise
        // take back the commit that landed meanwhile, not the one the user pressed Undo on.
        let undo = Undo::of_head(repo, expected_head)?;
        UserGit::in_repository(repo)
            .env("GIT_REFLOG_ACTION", UNDO_ACTION)
            .args(["reset", "--soft", "HEAD~1"])
            .run(Code::UndoError)?;

        Ok(undo)
    })
}

/// Restore the commit `undo` took back, refusing if HEAD has moved.
///
/// The inverse of the undo's soft reset: HEAD returns to the same commit, and the index and
/// files stay as the user left them, so anything staged since the undo is still staged, on
/// top of it.
///
/// # Errors
///
/// Returns `redo_stale` when HEAD has moved since the undo or the undone commit's one parent
/// is not HEAD, `redo_missing` when that commit is not in the repository, `redo_error` when
/// the reset fails, and the git error when HEAD or the commit will not read.
pub fn redo(repo: &git2::Repository, undo: Undo) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        check_redo(repo, undo)?;

        // The `--` keeps a file named like the oid from being read as a path.
        UserGit::in_repository(repo)
            .env("GIT_REFLOG_ACTION", REDO_ACTION)
            .args(["reset", "--soft", &undo.undone.to_string(), "--"])
            .run(Code::RedoError)
    })
}

#[cfg(test)]
mod tests;
