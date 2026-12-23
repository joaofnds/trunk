use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::{FileDiff, commit_files};
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_commit_files(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| commit_files(repo, oid)).await
}
