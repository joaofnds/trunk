use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) async fn updates_cancel<R: Runtime>(
    app: AppHandle<R>,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::cancel(&app))
        .await
        .map_err(|error| stopped("The update could not be cancelled", &error))
}
