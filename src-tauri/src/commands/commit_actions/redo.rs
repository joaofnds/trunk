use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::undo::{self, REDO_ACTION, Undo};

use super::on_repository;
use super::reflogged_reset::run_reflogged_reset;
use crate::state::OpenRepos;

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
    on_repository::change_among_open(&activity, &app, path, move |repos, path| {
        redo_commit_inner(
            path,
            &RedoRequest {
                undo: Undo {
                    undone: undone_oid,
                    lands_on: expected_head_oid,
                },
                expected_path: &expected_repo_path,
            },
            repos,
        )
    })
    .await
}

/// Restore the commit an undo took back, refusing if HEAD or the repository has moved.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `redo_stale` when the redo names a
/// different repository, HEAD has moved since the undo, or the named commit's one parent is not
/// HEAD, `redo_missing` when the named commit is not in the repository, `redo_error` when the
/// reset fails, and the git error when HEAD or the commit will not read.
pub fn redo_commit_inner(
    path: &str,
    request: &RedoRequest,
    state_map: &OpenRepos,
) -> Result<(), TrunkError> {
    // Two clones of one repository share every oid, so the position alone cannot
    // tell them apart. `path` names which repository this redo is allowed to
    // write to; a caller asking to redo on a different one is refused here too.
    if path != request.expected_path {
        return Err(TrunkError::new(
            Code::RedoStale,
            "This redo belongs to a different repository",
        ));
    }

    let dir = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        undo::check_redo(repo, request.undo)?;

        // The inverse of the undo's soft reset: HEAD returns to the same commit, and
        // the index and files stay as the user left them, so anything staged since
        // the undo is still staged, on top of it. The `--` keeps a file that happens
        // to be named like the oid from being read as a path.
        run_reflogged_reset(
            dir,
            REDO_ACTION,
            &["--soft", &request.undo.undone.to_string(), "--"],
            Code::RedoError,
        )
    })
}

pub struct RedoRequest<'a> {
    pub undo: Undo,
    /// The repository the undo ran in.
    pub expected_path: &'a str,
}

#[cfg(test)]
mod tests;
