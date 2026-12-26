use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::staging::unstage_paths;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn unstage_files(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<(), TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        unstage_paths(repo, &file_paths)
    })
    .await
}
