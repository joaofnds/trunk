use tauri::{AppHandle, Runtime};
use trunk_git::checkout;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;

#[tauri::command]
pub(crate) async fn checkout_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        checkout::commit(repo, oid)
    })
    .await
}
