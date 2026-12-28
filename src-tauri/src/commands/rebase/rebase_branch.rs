use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::operation::integration::Integration;
use trunk_git::operation::rebase;
use trunk_git::ref_name::RefName;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn rebase_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    onto_branch: RefName,
    app: AppHandle<R>,
) -> Result<Integration, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        rebase::start(repo, &onto_branch, user_git::command)
    })
    .await
}
