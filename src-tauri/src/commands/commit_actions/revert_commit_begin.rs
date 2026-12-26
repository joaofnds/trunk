use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::operation::revert::{self, RevertBeginResult};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn revert_commit_begin<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<RevertBeginResult, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        revert::start(repo, oid, user_git::command)
    })
    .await
}
