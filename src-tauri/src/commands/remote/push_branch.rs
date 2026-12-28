use tauri::{AppHandle, Runtime};
use trunk_git::branch_name::BranchName;
use trunk_git::error::TrunkError;

use crate::remote::{Pushed, RemoteCommand, push};
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn push_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    branch: BranchName,
    app: AppHandle<R>,
) -> Result<Pushed, TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    push::branch(&command, &branch).await
}
