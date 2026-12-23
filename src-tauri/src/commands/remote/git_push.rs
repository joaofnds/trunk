use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::remote::{RemoteCommand, push};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn git_push<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    push::head(&command).await
}
