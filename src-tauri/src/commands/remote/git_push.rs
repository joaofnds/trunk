use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::remote::{Pushed, RemoteCommand, push};
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn git_push<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<Pushed, TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    push::head(&command).await
}
