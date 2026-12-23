use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::undo::Undo;

use super::on_repository;
use crate::operation::undo::redo;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn redo_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    undone_oid: CommitId,
    expected_head_oid: CommitId,
    expected_repo_path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    ensure_undone_here(&path, &expected_repo_path)?;
    let undo = Undo {
        undone: undone_oid,
        lands_on: expected_head_oid,
    };

    on_repository::change(&activity, &app, path, move |repo| redo(repo, undo)).await
}

/// Two clones of one repository share every oid, so the position a redo names cannot tell
/// them apart. The undo's own path names the one repository its redo may write to.
fn ensure_undone_here(path: &str, undone_in: &str) -> Result<(), TrunkError> {
    if path == undone_in {
        return Ok(());
    }

    Err(TrunkError::new(
        Code::RedoStale,
        "This redo belongs to a different repository",
    ))
}

#[cfg(test)]
mod tests;
