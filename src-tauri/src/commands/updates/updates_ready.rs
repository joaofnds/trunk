use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) async fn updates_ready<R: Runtime>(
    app: AppHandle<R>,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::ready(&app))
        .await
        .map_err(|error| {
            stopped(
                "The updated application could not confirm readiness",
                &error,
            )
        })?
}
