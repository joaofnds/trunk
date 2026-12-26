use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::machines;

#[tauri::command]
pub(crate) async fn reconnect_machine<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
) -> Result<(), TrunkError> {
    activity
        .run_blocking(move || {
            machines::reconnect(&app, &machine);
            Ok(())
        })
        .await
}
