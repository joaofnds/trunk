use git2::BranchType;
use tauri::State;
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn commits_only_on_branch(
    activity: crate::activity::Activity,
    path: String,
    branch_name: BranchName,
    state: State<'_, RepoState>,
) -> Result<usize, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        commits_only_on_branch_inner(&path, &branch_name, repos)
    })
    .await
}

/// How many commits deleting local branch `branch_name` would leave on no other
/// branch, remote-tracking branch, tag, stash or HEAD.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when the
/// branch is missing or the history will not walk.
pub fn commits_only_on_branch_inner(
    path: &str,
    branch_name: &BranchName,
    state_map: &OpenRepos,
) -> Result<usize, TrunkError> {
    let repo = state_map.open(path)?;
    let branch = repo.find_branch(branch_name.as_str(), BranchType::Local)?;
    let own_ref = branch.get().name_bytes().to_vec();

    let mut walk = repo.revwalk()?;
    walk.push(branch.get().peel_to_commit()?.id())?;
    for reference in repo.references()? {
        let reference = reference?;
        if reference.name_bytes() == own_ref.as_slice() {
            continue;
        }
        if let Ok(commit) = reference.peel_to_commit() {
            walk.hide(commit.id())?;
        }
    }
    if let Ok(head) = repo.head()
        && let Ok(commit) = head.peel_to_commit()
    {
        walk.hide(commit.id())?;
    }

    walk.try_fold(0, |count, oid| oid.map(|_| count + 1))
        .map_err(TrunkError::from)
}
