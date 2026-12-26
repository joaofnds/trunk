use git2::Repository;

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, output_or, refusal};
use crate::operation::conflict_stop::Outcome;
use crate::operation::sequencer::Sequencer;
use crate::write_gate;

/// # Errors
///
/// Returns `conflict_in_progress` when files are already conflicted, `cherry_pick_empty` when
/// HEAD already has the commit's changes (the pick is then ended, since there is nothing left
/// to commit), and `cherry_pick_error` carrying git's own message when `users_git` will not
/// run or the pick fails for any other reason.
pub fn start(repo: &Repository, oid: CommitId, users_git: UsersGit) -> Result<Outcome, TrunkError> {
    let sequencer = Sequencer::CherryPick;

    write_gate::hold_for_git(repo, |repo| {
        sequencer.refuse_conflicts(repo)?;

        let output = output_or(
            users_git(repo).args(["cherry-pick", "--", &oid.to_string()]),
            Code::CherryPickError,
        )?;
        if output.status.success() {
            return Ok(Outcome::Landed);
        }

        if sequencer.has_nothing_to_commit(repo)? {
            sequencer.skip(repo, users_git)?;
            return Err(TrunkError::new(Code::CherryPickEmpty, refusal(&output)));
        }

        sequencer.stopped(repo, &output).map(Outcome::Stopped)
    })
}

#[cfg(all(test, unix))]
mod tests;
