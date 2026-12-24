use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;

use crate::remote::{RemoteCommand, push};

#[tauri::command]
pub(crate) async fn publish_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    branch: BranchName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    push::publish_branch(&command, &branch).await
}
