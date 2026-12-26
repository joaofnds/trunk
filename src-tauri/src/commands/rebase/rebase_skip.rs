use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::operation::conflict_stop::Outcome;
use trunk_git::operation::rebase;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn rebase_skip<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<Outcome, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        rebase::skip(repo, user_git::command)
    })
    .await
}
