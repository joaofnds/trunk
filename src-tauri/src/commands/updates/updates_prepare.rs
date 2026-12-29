use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::activity::UpdatePermit;
use crate::updates;

#[tauri::command]
pub(crate) async fn updates_prepare<R: Runtime>(
    app: AppHandle<R>,
    version: String,
) -> Result<UpdatePermit, TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::prepare(&app, &version))
        .await
        .map_err(|error| stopped("Preparation stopped unexpectedly", &error))?
}
