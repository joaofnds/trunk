use tauri::State;
use trunk_git::branch;
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn commits_only_on_branch(
    activity: crate::activity::Activity,
    path: RepoPath,
    branch_name: BranchName,
    state: State<'_, RepoState>,
) -> Result<usize, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        branch::commits_only_on(repo, &branch_name)
    })
    .await
}
