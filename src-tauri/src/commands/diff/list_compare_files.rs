use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::file_diff::Comparison;
use crate::file_status::FileStatus;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn list_compare_files(
    activity: crate::activity::Activity,
    path: RepoPath,
    base_oid: Option<CommitId>,
    target_oid: CommitId,
    state: State<'_, RepoState>,
) -> Result<Vec<FileStatus>, TrunkError> {
    let comparison = Comparison {
        base: base_oid,
        target: target_oid,
    };
    let files =
        on_repository::run(&activity, &state, path, move |repo| comparison.files(repo)).await?;

    Ok(files.into_iter().map(FileStatus::from).collect())
}
