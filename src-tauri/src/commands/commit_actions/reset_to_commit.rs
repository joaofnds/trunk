use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::reset::{ResetMode, reset};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn reset_to_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    mode: ResetMode,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| reset(repo, oid, mode)).await
}
