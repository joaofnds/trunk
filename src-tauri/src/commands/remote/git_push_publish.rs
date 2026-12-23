use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;
use trunk_git::remote_name::RemoteName;

use crate::remote::{ConfirmedPush, RemoteCommand, confirmed_push};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn git_push_publish<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    remote: RemoteName,
    branch: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    confirmed_push::publish(&command, ConfirmedPush { remote, branch }).await
}
