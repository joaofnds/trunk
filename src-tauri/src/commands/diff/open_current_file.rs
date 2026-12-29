use std::sync::Arc;

use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::on_repository;
use crate::file_diff::{CurrentSourceCache, FileDiff};
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn open_current_file(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_path: GitPath,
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
