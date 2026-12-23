use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::commands::branches::checkout_safely;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn checkout_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        check_out_commit(repo, oid)
    })
    .await
}

/// Detach HEAD onto a commit, carrying every uncommitted change the commit does not
/// touch, as a branch checkout does.
///
/// # Errors
///
/// Returns `dirty_workdir` when the checkout would overwrite an uncommitted change, and
/// the git error when `oid` is missing or the checkout fails.
pub fn check_out_commit(repo: &git2::Repository, oid: CommitId) -> Result<(), TrunkError> {
    let commit = repo.find_object(oid.oid(), Some(git2::ObjectType::Commit))?;

    checkout_safely(repo, &commit, || Ok(repo.set_head_detached(commit.id())?))
}
