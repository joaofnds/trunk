use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::stash;

use super::on_repository;

#[tauri::command]
pub(crate) async fn stash_save<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        stash::save_staged(repo, &message)
    })
    .await
}
