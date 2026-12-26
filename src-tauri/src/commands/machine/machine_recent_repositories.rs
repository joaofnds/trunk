use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::machines::Recent;

#[tauri::command]
pub(crate) async fn machine_recent_repositories<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
) -> Result<Recent, TrunkError> {
    activity
        .run_blocking(move || Ok(Recent::there(&app, &machine)))
        .await
}
