use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::repository::user_name;

use super::on_repository;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_user_name(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Option<String>, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| user_name(repo)).await
}
