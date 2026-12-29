use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::activity::UpdatePermit;
use crate::updates;

#[tauri::command]
pub(crate) async fn updates_install<R: Runtime>(
    app: AppHandle<R>,
    version: String,
    token: UpdatePermit,
) -> Result<(), TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::install(&app, &version, &token))
        .await
        .map_err(|error| {
            stopped(
                "The installer stopped unexpectedly; quit Trunk and reinstall manually",
                &error,
            )
        })?
}
