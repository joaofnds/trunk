use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::undo;

use super::on_repository;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn check_undo_available(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<bool, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| undo::is_available(repo)).await
}
