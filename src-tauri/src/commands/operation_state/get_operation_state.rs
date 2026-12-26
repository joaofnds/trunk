use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::operation::in_progress::OperationInfo;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn get_operation_state(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<OperationInfo, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        OperationInfo::read(repo)
    })
    .await
}
