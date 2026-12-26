use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::operation::commit::{self, NewMessage};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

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
        commit::create(repo, &message, user_git::command)
    })
    .await
}
