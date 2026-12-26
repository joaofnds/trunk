use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::operation::cherry_pick;
use trunk_git::operation::conflict_stop::Outcome;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn cherry_pick<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<Outcome, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        cherry_pick::start(repo, oid, user_git::command)
    })
    .await
}
