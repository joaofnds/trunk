use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::rebase;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn rebase_continue<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    message: Option<String>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        rebase::resume(repo, message.as_deref())
    })
    .await
}
