use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;

use crate::remote::{RemoteCommand, push};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn push_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    push::branch(&command, &branch).await
}
