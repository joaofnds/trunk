use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::tracked_files::{TrackedFile, tracked_files};

use super::on_repository;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_tracked_files(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Vec<TrackedFile>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| tracked_files(repo)).await
}
