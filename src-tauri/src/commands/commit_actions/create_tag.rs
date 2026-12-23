use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::tag;

use super::on_repository;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn create_tag<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    tag_name: String,
    message: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        tag::create(repo, oid, &tag_name.parse()?, &message)
    })
    .await
}
