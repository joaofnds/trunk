use tauri::State;
use trunk_git::conflict_resolution;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn can_take_sides(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_path: GitPath,
    state: State<'_, RepoState>,
) -> Result<bool, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        conflict_resolution::can_take_sides(repo, &file_path)
    })
    .await
}
