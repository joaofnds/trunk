use tauri::State;
use trunk_git::conflict_resolution::MergeReadPurpose;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::on_repository;
use crate::merge_editor::MergeSides;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn get_merge_sides(
    activity: crate::activity::Activity,
    path: RepoPath,
    file_path: GitPath,
    purpose: MergeReadPurpose,
    state: State<'_, RepoState>,
) -> Result<MergeSides, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        MergeSides::read(repo, &file_path, purpose)
    })
    .await
}
