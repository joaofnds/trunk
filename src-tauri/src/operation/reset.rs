use serde::Deserialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::write_gate;
use ts_rs::TS;

use crate::user_git::UserGit;

/// How much of the working copy a reset moves with HEAD: nothing, the index, or the index
/// and the files.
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
/// Returns `reset_error` carrying git's own message when `git` will not run or the reset
/// fails.
pub fn reset(repo: &git2::Repository, oid: CommitId, mode: ResetMode) -> Result<(), TrunkError> {
    write_gate::hold_for_git(repo, |repo| {
        UserGit::in_repository(repo)
            .args(["reset", mode.flag(), &oid.to_string()])
            .run(Code::ResetError)
    })
}
