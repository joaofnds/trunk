use tauri::{AppHandle, Runtime};
use trunk_git::branch;
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;

use super::on_repository;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn rename_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    old_name: BranchName,
    new_name: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        branch::rename(repo, &old_name, &new_name)
    })
    .await
}
