use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::operation::revert;
use ts_rs::TS;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[derive(Debug, serde::Serialize, TS)]
pub(crate) struct RevertBeginResult {
    pub message: Option<String>,
}

#[tauri::command]
pub(crate) async fn revert_commit_begin<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<RevertBeginResult, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        Ok(RevertBeginResult {
            message: revert::start(repo, oid, user_git::command)?,
        })
    })
    .await
}
