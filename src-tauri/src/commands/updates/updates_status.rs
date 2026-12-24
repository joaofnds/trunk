use tauri::{AppHandle, Runtime};

use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) fn updates_status<R: Runtime>(app: AppHandle<R>) -> UpdateStatus {
    updates::status(&app)
}
