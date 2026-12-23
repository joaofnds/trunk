use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::close;

/// Forget a repository, cancel its background fetch, and stop watching it. A remote
/// operation the user started runs on to its end.
///
/// # Errors
///
/// Never returns an error. The `Result` is the shape every command shares.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn close_repo<R: Runtime>(
    _activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    close(&app, &path);
    Ok(())
}
