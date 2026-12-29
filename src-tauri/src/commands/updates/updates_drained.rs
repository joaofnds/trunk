use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::activity::UpdatePermit;
use crate::updates;

#[tauri::command]
pub(crate) async fn updates_drained<R: Runtime>(
    app: AppHandle<R>,
    token: UpdatePermit,
) -> Result<(), TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::drained(&app, &token))
        .await
        .map_err(|error| stopped("Preparation stopped unexpectedly", &error))?
}
