use tauri::State;
use trunk_git::branch;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn commits_left_behind(
    activity: crate::activity::Activity,
    path: RepoPath,
    to: Option<CommitId>,
    state: State<'_, RepoState>,
) -> Result<usize, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        branch::commits_left_behind(repo, to)
    })
    .await
}
