use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::{CurrentSourceCache, FileDiff};
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn open_current_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    state: State<'_, RepoState>,
    cache: State<'_, CurrentSourceCache>,
) -> Result<Vec<FileDiff>, TrunkError> {
    let cache = cache.inner().clone();

    on_repository::run(&activity, &state, path, move |repo| {
        let file = cache.current_file_diff(repo, &file_path)?;

        Ok(vec![file.as_ref().clone()])
    })
    .await
}
