use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) async fn updates_check<R: Runtime>(
    app: AppHandle<R>,
) -> Result<UpdateStatus, TrunkError> {
    // The owned task settles its state even when a webview drops its IPC caller.
    tauri::async_runtime::spawn(updates::check(app))
        .await
        .map_err(|error| stopped("The update check stopped unexpectedly", &error))?
}
