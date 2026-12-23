use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::write_gate;

use super::Sequencer;
use crate::user_git::{UserGit, refusal};

/// Cherry-pick a commit onto HEAD.
///
/// # Errors
///
/// Returns `conflict_in_progress` when files are already conflicted, `conflict_state` when
/// the pick conflicts, `cherry_pick_empty` when HEAD already has the commit's changes (the
/// pick is then ended, since there is nothing left to commit), and `cherry_pick_error`
/// carrying git's own message when `git` will not run or the pick fails for any other
/// reason.
pub fn start(repo: &git2::Repository, oid: CommitId) -> Result<(), TrunkError> {
    let sequencer = Sequencer::CherryPick;

    write_gate::hold_for_git(repo, |repo| {
        sequencer.refuse_conflicts(repo)?;

        let output = UserGit::in_repository(repo)
            .args(["cherry-pick", "--", &oid.to_string()])
            .output()
            .map_err(|e| TrunkError::new(Code::CherryPickError, e.to_string()))?;
        if output.status.success() {
            return Ok(());
        }

        if sequencer.has_nothing_to_commit(repo)? {
            sequencer.skip(repo)?;
            return Err(TrunkError::new(Code::CherryPickEmpty, refusal(&output)));
        }

        Err(sequencer.stopped(repo, &output))
    })
}
