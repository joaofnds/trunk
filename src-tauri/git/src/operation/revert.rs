use git2::Repository;
use serde::Serialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or};
use crate::operation::conflict_stop::ConflictStop;
use crate::operation::prepared_message;
use crate::operation::sequencer::Sequencer;
use crate::{status, write_gate};

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RevertBeginResult {
    /// Staged, under the message git proposes.
    Ready {
        message: Option<String>,
    },
    Stopped(ConflictStop),
}

/// # Errors
///
/// Returns `conflict_in_progress` when files are already conflicted, `staged_changes` when
/// the index differs from HEAD, `revert_empty` when HEAD already undoes the commit's changes
/// (the revert is then ended, since there is nothing left to commit), `revert_error` carrying git's own message when `users_git`
/// will not run or the revert fails for any other reason, and `io_error` when the revert is staged
/// and its message will not read.
pub fn start(
    repo: &Repository,
    oid: CommitId,
    users_git: UsersGit,
) -> Result<RevertBeginResult, TrunkError> {
    let sequencer = Sequencer::Revert;

    write_gate::hold_for_git(repo, |repo| {
        sequencer.refuse_conflicts(repo)?;
        refuse_staged_changes(repo)?;

        let output = output_or(
            users_git(repo).args(["revert", "--no-commit", "--", &oid.to_string()]),
            Code::RevertError,
        )?;
        if !output.status.success() {
            return sequencer
                .stopped(repo, &output)
                .map(RevertBeginResult::Stopped);
        }

        if sequencer.has_nothing_to_commit(repo)? {
            sequencer.skip(repo, users_git)?;
            return Err(TrunkError::new(
                Code::RevertEmpty,
                "HEAD already undoes this commit's changes, so there was nothing to revert.",
            ));
        }

        // Read before the next writer can abort this revert or start another.
        Ok(RevertBeginResult::Ready {
            message: prepared_message::read(repo)?,
        })
    })
}

/// git's own revert refuses while anything is staged, because its commit would take
/// the staged changes too, and Abort would then throw them away. `--no-commit`
/// skips that check, so it is made here.
fn refuse_staged_changes(repo: &Repository) -> Result<(), TrunkError> {
    if !status::has_staged_changes(repo, &repo.index()?)? {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::StagedChanges,
        "Your staged changes would go into the revert commit. Commit or stash them, then revert.",
    ))
}

#[cfg(all(test, unix))]
mod tests;
