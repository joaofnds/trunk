use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::merge;

#[tauri::command]
pub(crate) async fn merge_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        merge::conclude(repo, &message)
    })
    .await
}
