use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::remote_name::RemoteName;

use super::on_repository;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_remotes(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Vec<RemoteName>, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| {
        Ok(RemoteName::configured(repo)?)
    })
    .await
}
