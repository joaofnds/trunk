use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::remote::{RemoteCommand, branch};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_remote_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch_name: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    branch::delete(&command, &branch_name).await
}
