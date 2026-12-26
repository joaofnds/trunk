use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::operation::merge::{self, MergeBeginResult};
use trunk_git::ref_name::RefName;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn merge_branch_begin<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    branch: RefName,
    app: AppHandle<R>,
) -> Result<MergeBeginResult, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        merge::start(repo, &branch, user_git::command)
    })
    .await
}
