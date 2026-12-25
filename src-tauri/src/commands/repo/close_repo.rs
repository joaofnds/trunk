use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::close;
use crate::repo_path::RepoPath;

/// Forget a repository, cancel its background fetch, and stop watching it. A remote
/// operation the user started runs on to its end.
#[tauri::command]
pub(crate) async fn close_repo<R: Runtime>(
    _activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    close(&app, &path);
    Ok(())
}
