use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::activity::UpdatePermit;
use crate::updates::{self, UpdateStatus};

#[tauri::command]
pub(crate) fn updates_abort<R: Runtime>(
    app: AppHandle<R>,
    token: UpdatePermit,
) -> Result<UpdateStatus, TrunkError> {
    updates::abort(&app, &token)
}
