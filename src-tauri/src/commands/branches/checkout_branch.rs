use tauri::{AppHandle, Runtime};
use trunk_git::branch;
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;

use super::on_repository;

#[tauri::command]
pub(crate) async fn checkout_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch_name: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        branch::check_out(repo, &branch_name)
    })
    .await
}
