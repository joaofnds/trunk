use tauri::{AppHandle, Runtime};

use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) fn updates_cancel<R: Runtime>(app: AppHandle<R>) -> UpdateStatus {
    updates::cancel(&app)
}
