use tauri::State;
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;
use trunk_git::worktree::BranchHold;

use super::on_repository;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn branch_hold(
    activity: crate::activity::Activity,
    path: String,
    branch_name: BranchName,
    state: State<'_, RepoState>,
) -> Result<BranchHold, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        branch_hold_inner(&path, &branch_name, repos)
    })
    .await
}

/// Which worktree holds local branch `branch_name`, so Delete can offer to remove it.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the
/// repository will not open or its worktrees will not list.
pub fn branch_hold_inner(
    path: &str,
    branch_name: &BranchName,
    state_map: &OpenRepos,
) -> Result<BranchHold, TrunkError> {
    let repo = state_map.open(path)?;
    trunk_git::worktree::assess(&repo, branch_name, &open_tabs(state_map))
}

pub(super) fn open_tabs(state_map: &OpenRepos) -> Vec<std::path::PathBuf> {
    state_map
        .locations()
        .filter_map(|(_, location)| location.canonicalize().ok())
        .collect()
}
