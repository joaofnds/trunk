use tauri::State;
use trunk_git::conflict_resolution::MarkConfirmation;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn prepare_mark_resolved(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_paths: Vec<GitPath>,
    state: State<'_, RepoState>,
) -> Result<MarkConfirmation, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        MarkConfirmation::read(repo, &file_paths)
    })
    .await
}
