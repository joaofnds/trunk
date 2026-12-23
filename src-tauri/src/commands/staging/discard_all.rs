use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::staging;

use super::on_repository;
use crate::git_path::GitPath;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn discard_all(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        staging::discard_all(repo, &file_paths)
    })
    .await
}
