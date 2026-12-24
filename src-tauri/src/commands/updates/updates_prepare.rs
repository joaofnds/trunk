use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::activity::UpdatePermit;
use crate::updates;

#[tauri::command]
pub(crate) fn updates_prepare<R: Runtime>(
    app: AppHandle<R>,
    version: String,
) -> Result<UpdatePermit, TrunkError> {
    updates::prepare(&app, &version)
}
