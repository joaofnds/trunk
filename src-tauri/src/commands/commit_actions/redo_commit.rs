use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::undo::Undo;

use super::on_repository;
use crate::operation::undo::redo;

#[tauri::command]
pub(crate) async fn redo_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    undone_oid: CommitId,
    expected_head_oid: CommitId,
    expected_repo_path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    UndoneIn(&expected_repo_path).allow_redo_in(&path)?;
    let undo = Undo {
        undone: undone_oid,
        lands_on: expected_head_oid,
    };

    on_repository::change(&activity, &app, path, move |repo| redo(repo, undo)).await
}

/// The path of the repository an undo ran in, the only one its redo may write to.
///
/// Two clones of one repository share every oid, so the position a redo names cannot tell
/// them apart.
struct UndoneIn<'a>(&'a str);

impl UndoneIn<'_> {
    fn allow_redo_in(&self, path: &str) -> Result<(), TrunkError> {
        if path == self.0 {
            return Ok(());
        }

        Err(TrunkError::new(
            Code::RedoStale,
            "This redo belongs to a different repository",
        ))
    }
}

#[cfg(test)]
mod tests;
