use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::operation::cherry_pick;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn cherry_pick<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        cherry_pick::start(repo, oid)
    })
    .await
}
