use tauri::{AppHandle, Runtime};
use trunk_git::checkout;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn checkout_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        checkout::commit(repo, oid, user_git::command)
    })
    .await
}
