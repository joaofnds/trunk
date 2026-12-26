use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::undo::{Undo, undo};
use ts_rs::TS;

use super::on_repository;
use crate::repo_path::RepoPath;
use crate::user_git;

#[derive(Debug, serde::Serialize, Clone, TS)]
pub(crate) struct UndoResult {
    /// A redo restores the undone commit onto this position and nowhere else, since after a
    /// checkout, a reset or a new commit it would move the branch off that history.
    pub head_oid: CommitId,
    pub undone_oid: CommitId,
}

impl From<Undo> for UndoResult {
    fn from(undo: Undo) -> Self {
        Self {
            head_oid: undo.lands_on,
            undone_oid: undo.undone,
        }
    }
}

#[tauri::command]
pub(crate) async fn undo_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    expected_head_oid: CommitId,
    app: AppHandle<R>,
) -> Result<UndoResult, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        undo(repo, expected_head_oid, user_git::command).map(UndoResult::from)
    })
    .await
}
