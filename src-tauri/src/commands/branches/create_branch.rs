use tauri::{AppHandle, Runtime};
use trunk_git::branch;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn create_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    name: String,
    from_oid: Option<CommitId>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        branch::create(repo, &name, from_oid)
    })
    .await
}
