use tauri::State;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::on_repository;
use crate::file_diff::{FileDiff, unstaged_file};
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn diff_unstaged(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Option<FileDiff>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        unstaged_file(repo, &file_path, &options)
    })
    .await
}
