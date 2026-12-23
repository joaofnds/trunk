use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::merge;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn merge_abort<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| merge::abort(repo)).await
}
