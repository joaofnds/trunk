use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::write_gate;

use super::Sequencer;
use crate::user_git::UserGit;

/// Stage a revert without committing, so the message can be edited first, and answer the
/// message git wrote for it.
///
/// # Errors
///
/// Returns `conflict_in_progress` when files are already conflicted, `staged_changes` when
/// the index differs from HEAD, `conflict_state` when the revert conflicts, `revert_empty`
/// when HEAD already undoes the commit's changes (the revert is then ended, since there is
/// nothing left to commit), and `revert_error` carrying git's own message when `git` will
/// not run or the revert fails for any other reason.
pub fn start(repo: &git2::Repository, oid: CommitId) -> Result<Option<String>, TrunkError> {
    let sequencer = Sequencer::Revert;

    write_gate::hold_for_git(repo, |repo| {
        sequencer.refuse_conflicts(repo)?;
        refuse_staged_changes(repo)?;

        let output = UserGit::in_repository(repo)
            .args(["revert", "--no-commit", "--", &oid.to_string()])
            .output()
            .map_err(|e| TrunkError::new(Code::RevertError, e.to_string()))?;
        if !output.status.success() {
            return Err(sequencer.stopped(repo, &output));
        }

        if sequencer.has_nothing_to_commit(repo)? {
            sequencer.skip(repo)?;
            return Err(TrunkError::new(
                Code::RevertEmpty,
                "HEAD already undoes this commit's changes, so there was nothing to revert.",
            ));
        }

        // Read before the next writer can abort this revert or start another. Its
        // `# Conflicts:` lines are stripped by the commit, never here.
        Ok(std::fs::read_to_string(repo.path().join("MERGE_MSG")).ok())
    })
}

/// git's own revert refuses while anything is staged, because its commit would take
/// the staged changes too, and Abort would then throw them away. `--no-commit`
/// skips that check, so it is made here.
fn refuse_staged_changes(repo: &git2::Repository) -> Result<(), TrunkError> {
    let head_tree = repo.head()?.peel_to_tree()?;
    let index = repo.index()?;
    let staged = repo.diff_tree_to_index(Some(&head_tree), Some(&index), None)?;
    if staged.deltas().len() == 0 {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::StagedChanges,
        "Your staged changes would go into the revert commit. Commit or stash them, then revert.",
    ))
}

#[cfg(test)]
mod tests;
