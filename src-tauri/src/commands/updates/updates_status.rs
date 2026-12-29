use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) async fn updates_status<R: Runtime>(
    app: AppHandle<R>,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::status(&app))
        .await
        .map_err(|error| stopped("The state of updates could not be read", &error))
}
