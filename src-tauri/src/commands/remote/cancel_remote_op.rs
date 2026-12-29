use tauri::State;
use trunk_git::error::TrunkError;

use crate::repo_path::RepoPath;
use crate::state::RunningOp;

#[tauri::command]
pub(crate) async fn cancel_remote_op(
    _activity: crate::activity::Activity,
    path: RepoPath,
    running: State<'_, RunningOp>,
) -> Result<(), TrunkError> {
    let process = running.0.lock().unwrap().cancel(&path);
    if let Some(process) = process {
        process.stop();
    }

    Ok(())
}
