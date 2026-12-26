use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use crate::machines::Folder;

#[tauri::command]
pub(crate) async fn machine_folder<R: Runtime>(
    activity: crate::activity::Activity,
    app: AppHandle<R>,
    machine: String,
    folder: String,
) -> Result<Folder, TrunkError> {
    activity
        .run_blocking(move || Ok(Folder::there(&app, &machine, folder)))
        .await
}
