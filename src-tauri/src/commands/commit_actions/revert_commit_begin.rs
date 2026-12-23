use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::on_repository;
use crate::operation::revert;

/// A revert staged without conflicts, whose editor opens on `message`. A conflicted
/// revert is refused as `conflict_state` instead.
#[derive(Debug, serde::Serialize, TS)]
pub struct RevertBeginResult {
    pub message: Option<String>,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn revert_commit_begin<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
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
