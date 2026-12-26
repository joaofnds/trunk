use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::undo::{Undo, redo};

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[tauri::command]
pub(crate) async fn redo_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    undone_oid: CommitId,
    expected_head_oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let undo = Undo {
        undone: undone_oid,
        lands_on: expected_head_oid,
    };

    on_repository::change(&activity, &app, path, move |repo| {
        redo(repo, undo, user_git::command)
    })
    .await
}
