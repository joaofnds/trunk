use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::operation::conflict_stop::Outcome;
use trunk_git::stash;

use super::on_repository;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn stash_apply<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<Outcome, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| stash::apply(repo, oid)).await
}
