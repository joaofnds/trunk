use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::operation::prepared_message;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn get_merge_message(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<Option<String>, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| prepared_message::read(repo)).await
}
