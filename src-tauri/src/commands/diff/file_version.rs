use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;

use super::on_repository;
use crate::file_diff::{self, FileDiff};
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn file_version(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    file_path: GitPath,
    options: DiffRequestOptions,
    state: State<'_, RepoState>,
) -> Result<Option<FileDiff>, TrunkError> {
    on_repository::run(&activity, &state, path, move |repo| {
        file_diff::file_version(repo, oid, &file_path, &options)
    })
    .await
}
