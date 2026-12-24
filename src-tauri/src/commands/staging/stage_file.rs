use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::staging::stage_paths;

use super::on_repository;
use crate::git_path::GitPath;
use crate::state::RepoState;
use crate::user_git;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn stage_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        stage_paths(repo, &[file_path], user_git::command)
    })
    .await
}
