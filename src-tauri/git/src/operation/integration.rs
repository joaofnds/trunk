use git2::Repository;
use serde::Serialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::head;
use crate::operation::conflict_stop::{ConflictStop, Outcome};
use crate::operation::in_progress::OperationKind;

/// What became of bringing another branch's commits into the one checked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Integration {
    UpToDate,
    Landed,
    Stopped(ConflictStop),
}

impl Integration {
    /// # Errors
    ///
    /// Returns the git error when HEAD or its commit will not read.
    pub fn of(
        repo: &Repository,
        outcome: Outcome,
        head_before: Option<CommitId>,
    ) -> Result<Self, TrunkError> {
        Ok(match outcome {
            Outcome::Stopped(stop) => Self::Stopped(stop),
            Outcome::Landed if brought_nothing(repo, head_before)? => Self::UpToDate,
            Outcome::Landed => Self::Landed,
        })
    }
}

/// HEAD also stays put where the branch's `mergeOptions` have git leave a merge or a
/// squash for the user to commit.
///
/// # Errors
///
/// Returns the git error when HEAD or its commit will not read.
pub(super) fn brought_nothing(
    repo: &Repository,
    head_before: Option<CommitId>,
) -> Result<bool, TrunkError> {
    let waits_for_a_commit =
        OperationKind::under_way(repo).is_some() || repo.path().join("SQUASH_MSG").exists();

    Ok(!waits_for_a_commit && head::commit_id(repo)? == head_before)
}
