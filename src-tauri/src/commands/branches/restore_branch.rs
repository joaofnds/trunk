use tauri::{AppHandle, Manager, Runtime};
use trunk_git::branch::{self, Deletions};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn restore_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    deletion: u64,
    seen_head_oid: Option<CommitId>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let handle = app.clone();

    on_repository::change(&activity, &app, path, move |repo| {
        branch::restore(repo, deletion, seen_head_oid, &handle.state::<Deletions>())
    })
    .await
}
