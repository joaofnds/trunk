use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::background_fetch::FetchReport;
use crate::remote::{PullStrategy, RemoteCommand, fetch, pull};
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn git_pull<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    strategy: Option<PullStrategy>,
    app: AppHandle<R>,
) -> Result<Option<FetchReport>, TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;
    pull::run(&command, strategy).await?;

    Ok(fetch::report(&command))
}
