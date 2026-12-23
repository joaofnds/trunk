use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::close;
use crate::state::RunningOp;

/// Close a repository, killing any remote operation still running on it.
///
/// # Errors
///
/// Never returns an error. The `Result` is the shape every command shares.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn force_close_repo<R: Runtime>(
    _activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let process = app.state::<RunningOp>().0.lock().unwrap().cancel(&path);
    if let Some(process) = process {
        process.stop();
    }

    close(&app, &path);
    Ok(())
}
