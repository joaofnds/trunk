use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::in_progress::OperationInfo;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_operation_state(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<OperationInfo, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        Ok(OperationInfo::read(repo))
    })
    .await
}
