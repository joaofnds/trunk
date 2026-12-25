use tauri::{AppHandle, Runtime};
use trunk_git::branch;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn create_branch<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    name: String,
    from_oid: Option<CommitId>,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        branch::create(repo, &name, from_oid, user_git::command)
    })
    .await
}
