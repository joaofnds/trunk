use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::{self, FileDiff};
use crate::git_path::GitPath;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn file_version(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        file_diff::file_version(repo, oid, &file_path, &options)
    })
    .await
}
