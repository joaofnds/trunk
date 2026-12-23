use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::staging::discard_paths;

use super::on_repository;
use crate::git_path::GitPath;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn discard_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        discard_paths(repo, &[file_path])
    })
    .await
}
