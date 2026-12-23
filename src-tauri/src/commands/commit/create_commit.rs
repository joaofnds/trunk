use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::commit::{self, NewMessage};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn create_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    subject: String,
    body: Option<String>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let message = NewMessage { subject, body };

    on_repository::change(&activity, &app, path, move |repo| {
        commit::create(repo, &message)
    })
    .await
}
