use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::continue_operation::continue_operation;
use crate::operation::{Conclusion, Sequencer};

#[tauri::command]
pub(crate) async fn cherry_pick_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: Option<String>,
    app: AppHandle<R>,
) -> Result<Conclusion, TrunkError> {
    continue_operation(Sequencer::CherryPick, &activity, &app, path, message).await
}
