use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::remote::pull::{self, Pulled};
use crate::remote::{PullStrategy, RemoteCommand};
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn git_pull<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    strategy: Option<PullStrategy>,
    app: AppHandle<R>,
) -> Result<Pulled, TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    pull::run(&command, strategy).await
}
