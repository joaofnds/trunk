use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::head;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn head_oid(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<Option<CommitId>, TrunkError> {
    on_repository::run(&activity, &state, path, |repo| head::commit_id(repo)).await
}
