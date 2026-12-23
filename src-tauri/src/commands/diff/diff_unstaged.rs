use tauri::State;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::{FileDiff, unstaged_file};
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn diff_unstaged(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Vec<FileDiff>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        unstaged_file(repo, &file_path, &options)
    })
    .await
}
