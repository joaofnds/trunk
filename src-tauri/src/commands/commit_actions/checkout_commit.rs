use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::commands::branches::checkout_safely;
use crate::state::OpenRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn checkout_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        checkout_commit_inner(path, &oid, repos)
    })
    .await
}

/// Detach HEAD onto a commit, carrying every uncommitted change the commit does not
/// touch, as a branch checkout does.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `dirty_workdir` when the
/// checkout would overwrite an uncommitted change, and the git error when `oid` does
/// not resolve or the checkout fails.
pub fn checkout_commit_inner(
    path: &str,
    oid: &str,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    let repo = state_map.open(path)?;
    let commit = repo.revparse_single(oid)?;

    checkout_safely(&repo, &commit, || Ok(repo.set_head_detached(commit.id())?))
}
