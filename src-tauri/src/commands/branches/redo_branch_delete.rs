use tauri::{AppHandle, Manager, Runtime};
use trunk_git::branch::{self, DeletedBranch, Deletions};
use trunk_git::branch_name::BranchName;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn redo_branch_delete<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    branch_name: BranchName,
    expected_tip: CommitId,
    app: AppHandle<R>,
) -> Result<DeletedBranch, TrunkError> {
    let handle = app.clone();

    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        branch::delete_again(
            &repos.open(path)?,
            &branch_name,
            expected_tip,
            &repos.canonical_locations(),
            &handle.state::<Deletions>(),
        )
    })
    .await
}
