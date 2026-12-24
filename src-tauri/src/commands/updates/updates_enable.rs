use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) async fn updates_enable<R: Runtime>(
    app: AppHandle<R>,
    enabled: bool,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::enable(&app, enabled))
        .await
        .map_err(|_| stopped("Update settings could not be saved"))?
}
