use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::staging;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;
use crate::user_git;

#[tauri::command]
pub(crate) async fn stage_all(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        staging::stage_all(repo, user_git::command)
    })
    .await
}
