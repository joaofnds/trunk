use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::stopped;
use crate::activity::UpdatePermit;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) async fn updates_abort<R: Runtime>(
    app: AppHandle<R>,
    token: UpdatePermit,
) -> Result<UpdateStatus, TrunkError> {
    tauri::async_runtime::spawn_blocking(move || updates::abort(&app, &token))
        .await
        .map_err(|error| stopped("The update could not be put off", &error))?
}
