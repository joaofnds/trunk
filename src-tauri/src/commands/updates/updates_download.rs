use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) async fn updates_download<R: Runtime>(
    app: AppHandle<R>,
    version: String,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn(async move { updates::download(app, &version).await })
        .await
        .map_err(|error| stopped("The update download stopped unexpectedly", &error))?
}
