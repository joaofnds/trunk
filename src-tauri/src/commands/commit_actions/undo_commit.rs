use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::undo::Undo;
use ts_rs::TS;

use super::on_repository;
use crate::operation::undo::undo;

#[derive(Debug, serde::Serialize, Clone, TS)]
pub struct UndoResult {
    /// Where the undo left HEAD. A redo restores the undone commit onto this
    /// position and nowhere else: replayed after a checkout, a reset or a new
    /// commit it would move the branch off that history, so the caller carries
    /// this to tell the two apart.
    pub head_oid: CommitId,
    /// The commit the undo took back. Redo moves the branch back to it, so the
    /// same commit returns rather than a new one built from today's index.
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

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn undo_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    expected_head_oid: CommitId,
    app: AppHandle<R>,
) -> Result<UndoResult, TrunkError> {
    on_repository::change(&activity, &app, path, move |repo| {
        undo(repo, expected_head_oid).map(UndoResult::from)
    })
    .await
}
