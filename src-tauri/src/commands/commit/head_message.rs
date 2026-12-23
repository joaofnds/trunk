use serde::{Deserialize, Serialize};
use tauri::State;
use trunk_git::commit::{body, summary};
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::on_repository;
use crate::state::RepoState;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct HeadCommitMessage {
    /// The commit the message belongs to. An amend names it, so that the commit
    /// replaced is the one the user was shown, not one that landed meanwhile.
    pub oid: String,
    pub subject: String,
    pub body: Option<String>,
}

impl HeadCommitMessage {
    /// # Errors
    ///
    /// Returns the git error when HEAD is unborn or does not peel to a commit.
    pub fn read(repo: &git2::Repository) -> Result<Self, TrunkError> {
        let commit = repo.head()?.peel_to_commit()?;

        Ok(Self {
            oid: commit.id().to_string(),
            subject: summary(&commit),
            body: body(&commit),
        })
    }
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_head_commit_message(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<HeadCommitMessage, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        HeadCommitMessage::read(repo)
    })
    .await
}
