use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::commit_files;
use crate::file_status::FileStatus;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn list_commit_files(
    activity: crate::activity::Activity,
    path: RepoPath,
    oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<Vec<FileStatus>, TrunkError> {
    let files =
        on_repository::run(&activity, &state, path, move |repo| commit_files(repo, oid)).await?;

    Ok(files.into_iter().map(FileStatus::from).collect())
}
