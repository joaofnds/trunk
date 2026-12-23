use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::remote::PushTarget;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_push_target(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<PushTarget, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| PushTarget::read(repo)).await
}
