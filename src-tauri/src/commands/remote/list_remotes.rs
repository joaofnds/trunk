use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::remote_name::RemoteName;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn list_remotes(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<Vec<RemoteName>, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        Ok(RemoteName::configured(repo)?)
    })
    .await
}
