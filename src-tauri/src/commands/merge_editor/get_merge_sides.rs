use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor::{MergeReadPurpose, MergeSides};
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_merge_sides(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    purpose: Option<MergeReadPurpose>,
    state: State<'_, RepoState>,
) -> Result<MergeSides, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        MergeSides::read(repo, &file_path, purpose.unwrap_or_default())
    })
    .await
}
