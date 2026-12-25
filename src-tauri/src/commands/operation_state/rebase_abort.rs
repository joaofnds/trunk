use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::rebase;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn rebase_abort<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| rebase::abort(repo)).await
}
