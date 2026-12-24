use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::close;

/// Forget a repository, cancel its background fetch, and stop watching it. A remote
/// operation the user started runs on to its end.
#[tauri::command]
pub(crate) async fn close_repo<R: Runtime>(
    _activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    close(&app, &path);
    Ok(())
}
