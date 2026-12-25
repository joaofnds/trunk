use tauri::State;
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;
use trunk_git::worktree::{self, BranchHold};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn branch_hold(
    activity: crate::activity::Activity,
    path: RepoPath,
    branch_name: BranchName,
    state: State<'_, RepoState>,
) -> Result<BranchHold, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        worktree::assess(
            &repos.open(&path)?,
            &branch_name,
            &repos.canonical_locations(),
        )
    })
    .await
}
