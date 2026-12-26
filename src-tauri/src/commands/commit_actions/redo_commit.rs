use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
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
    expected_repo_path: RepoPath,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    UndoneIn(&expected_repo_path).allow_redo_in(&path)?;
    let undo = Undo {
        undone: undone_oid,
        lands_on: expected_head_oid,
    };

    on_repository::change(&activity, &app, path, move |repo| {
        redo(repo, undo, user_git::command)
    })
    .await
}

/// Two clones of one repository share every oid, so the position a redo names cannot tell
/// them apart.
struct UndoneIn<'a>(&'a RepoPath);

impl UndoneIn<'_> {
    fn allow_redo_in(&self, path: &RepoPath) -> Result<(), TrunkError> {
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
