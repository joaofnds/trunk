use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::undo;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn check_undo_available(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<bool, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| undo::is_available(repo)).await
}
