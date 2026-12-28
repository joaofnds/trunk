use serde::{Deserialize, Serialize};
use tauri::State;
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::head;
use ts_rs::TS;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct HeadCommitMessage {
    /// An amend names it, so that the commit replaced is the one the user was shown, not
    /// one that landed meanwhile.
    pub oid: CommitId,
    pub message: String,
}

impl HeadCommitMessage {
    /// # Errors
    ///
    /// Returns `unborn_branch` before the first commit, and the git error when HEAD or its
    /// commit will not read.
    pub fn read(repo: &git2::Repository) -> Result<Self, TrunkError> {
        let commit = head::commit(repo)?.ok_or_else(|| {
            TrunkError::new(Code::UnbornBranch, "There is no commit to amend yet.")
        })?;

        Ok(Self {
            oid: commit.id().into(),
            message: commit::message(&commit),
        })
    }
}

#[tauri::command]
pub(crate) async fn get_head_commit_message(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<HeadCommitMessage, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        HeadCommitMessage::read(repo)
    })
    .await
}
