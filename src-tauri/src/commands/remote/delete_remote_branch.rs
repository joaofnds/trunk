use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::ref_name::RefName;

use crate::remote::{RemoteCommand, branch};
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn delete_remote_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    branch_name: RefName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    branch::delete(&command, branch_name).await
}
