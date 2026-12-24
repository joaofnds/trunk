use std::sync::Arc;

use tauri::State;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::{CurrentSourceCache, FileDiff};
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn open_current_file(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    state: State<'_, RepoState>,
    cache: State<'_, CurrentSourceCache>,
) -> Result<FileDiff, TrunkError> {
    let cache = cache.inner().clone();

    on_repository::run(&activity, &state, path, move |repo| {
        cache
            .current_file_diff(repo, &file_path)
            .map(Arc::unwrap_or_clone)
    })
    .await
}
