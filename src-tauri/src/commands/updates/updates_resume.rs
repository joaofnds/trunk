use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::updates;

#[tauri::command]
pub(crate) async fn updates_resume<R: Runtime>(app: AppHandle<R>) -> Result<(), TrunkError> {
    tauri::async_runtime::spawn_blocking(move || {
        updates::resume_after_update(&app).map_err(TrunkError::from)
    })
    .await
    .map_err(|error| {
        stopped(
            "Repositories could not be refreshed after the update was deferred",
            &error,
        )
    })?
}
