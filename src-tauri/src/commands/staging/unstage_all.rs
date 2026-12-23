use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::staging;

use super::on_repository;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn unstage_all(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::run(&activity, &state, path, |repo| staging::unstage_all(repo)).await
}
