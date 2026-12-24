use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::remote::{RemoteCommand, push};

#[tauri::command]
pub(crate) async fn git_push<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let command = RemoteCommand::on(&activity, &app, &path)?;

    push::head(&command).await
}
