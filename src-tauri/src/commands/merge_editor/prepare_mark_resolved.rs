use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor::MarkConfirmation;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn prepare_mark_resolved(
    activity: crate::activity::Activity,
    path: String,
    file_paths: Vec<String>,
    state: State<'_, RepoState>,
) -> Result<MarkConfirmation, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        MarkConfirmation::read(repo, &file_paths)
    })
    .await
}
