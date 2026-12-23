use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::on_repository;
use crate::operation::merge;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn merge_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: Option<String>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let message = message.ok_or_else(|| {
        TrunkError::new(Code::MergeError, "merge_continue requires a commit message")
    })?;

    on_repository::change(&activity, &app, path, move |repo| {
        merge::conclude(repo, &message)
    })
    .await
}
