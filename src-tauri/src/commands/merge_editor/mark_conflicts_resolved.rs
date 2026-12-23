use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::merge_editor::{ConfirmedFile, mark_resolved};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn mark_conflicts_resolved<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    files: Vec<ConfirmedFile>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change_files(&activity, &app, path, move |repo| {
        mark_resolved(repo, &files)
    })
    .await
}
