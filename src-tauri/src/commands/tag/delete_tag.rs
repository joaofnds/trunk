use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_git::tag;
use trunk_git::tag_name::TagName;

use super::on_repository;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn delete_tag<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    tag_name: TagName,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        tag::delete(repo, &tag_name)
    })
    .await
}
