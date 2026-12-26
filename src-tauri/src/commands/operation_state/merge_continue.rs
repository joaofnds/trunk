use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::operation::merge;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn merge_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    message: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        merge::conclude(repo, &message, user_git::command)
    })
    .await
}
