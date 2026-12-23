use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::commit::{self, AmendMessage, NewMessage};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn amend_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    message: Option<NewMessage>,
    expected_head_oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let message = message.map_or(AmendMessage::Keep, AmendMessage::Replace);

    on_repository::change(&activity, &app, path, move |repo| {
        commit::amend(repo, expected_head_oid, &message)
    })
    .await
}
