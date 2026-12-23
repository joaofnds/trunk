use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::background_fetch::FetchReport;
use crate::remote::{RemoteCommand, fetch};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn git_fetch<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<Option<FetchReport>, TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    fetch::every_remote(&command).await
}
