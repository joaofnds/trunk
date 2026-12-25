use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::commit::{self, NewMessage};
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn create_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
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
