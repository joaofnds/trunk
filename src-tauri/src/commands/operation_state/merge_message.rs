use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::merge;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_merge_message(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Option<String>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        Ok(merge::message(repo))
    })
    .await
}
