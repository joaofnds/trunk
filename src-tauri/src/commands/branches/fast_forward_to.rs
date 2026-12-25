use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::merge;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn fast_forward_to<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    target_oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        merge::fast_forward(repo, target_oid)
    })
    .await
}
