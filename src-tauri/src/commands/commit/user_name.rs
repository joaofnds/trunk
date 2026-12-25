use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::repository::user_name;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn get_user_name(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<Option<String>, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| user_name(repo)).await
}
