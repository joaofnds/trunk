use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::file_stat::{FileStat, commit_file_stats};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn commit_stat(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<Vec<FileStat>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        commit_file_stats(repo, oid)
    })
    .await
}
