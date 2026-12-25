use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::on_repository;
use crate::operation::revert;
use crate::repo_path::RepoPath;

/// A revert staged without conflicts, whose editor opens on `message`. A conflicted
/// revert is refused as `conflict_state` instead.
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
            message: revert::start(repo, oid)?,
        })
    })
    .await
}
