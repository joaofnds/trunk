use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::close;
use crate::repo_path::RepoPath;
use crate::state::RunningOp;

/// Close a repository, killing any remote operation still running on it.
#[tauri::command]
pub(crate) async fn force_close_repo<R: Runtime>(
    _activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let process = app.state::<RunningOp>().0.lock().unwrap().cancel(&path);
    if let Some(process) = process {
        process.stop();
    }

    close(&app, &path);
    Ok(())
}
