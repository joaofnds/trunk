use git2::Repository;
use serde::Deserialize;
use ts_rs::TS;

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_process::{UsersGit, run};
use crate::write_gate;

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, TS)]
#[serde(rename_all = "lowercase")]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}

impl ResetMode {
    const fn flag(self) -> &'static str {
        match self {
            Self::Soft => "--soft",
            Self::Mixed => "--mixed",
            Self::Hard => "--hard",
        }
    }
}

/// # Errors
///
/// Returns `reset_error` carrying git's own message when `users_git` will not run or the
/// reset fails.
pub fn reset(
    repo: &Repository,
    oid: CommitId,
    mode: ResetMode,
    users_git: UsersGit,
) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        run(
            users_git(repo).args(["reset", mode.flag(), &oid.to_string()]),
            Code::ResetError,
        )
    })
}

#[cfg(test)]
mod tests;
