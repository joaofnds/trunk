use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::operation::sequencer::{Conclusion, Sequencer};

use crate::commands::operation::continue_operation::continue_operation;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn cherry_pick_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    message: Option<String>,
    app: AppHandle<R>,
) -> Result<Conclusion, TrunkError> {
    continue_operation(Sequencer::CherryPick, &activity, &app, path, message).await
}
