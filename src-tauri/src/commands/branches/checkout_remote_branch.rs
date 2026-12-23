use tauri::{AppHandle, Runtime};
use trunk_git::branch;
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;

use super::on_repository;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn checkout_remote_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    remote_ref: String,
    app: AppHandle<R>,
) -> Result<BranchName, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        branch::check_out_remote(repo, &remote_ref)
    })
    .await
}
