use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::head::head_if_still;
use super::on_repository;
use super::reflogged_reset::{REDO_ACTION, run_reflogged_reset};
use crate::state::OpenRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn redo_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    undone_oid: String,
    expected_head_oid: String,
    expected_repo_path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    on_repository::change(&activity, &app, path, move |repos, path| {
        redo_commit_inner(
            path,
            &RedoRequest {
                undone_oid: &undone_oid,
                expected_head_oid: &expected_head_oid,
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
    let repo_dir = state_map.path_for(path)?;
    state_map.hold_for_git(path, |repo| {
        let Some(current) = head_if_still(repo, request.expected_head_oid)?.map(|c| c.id()) else {
            return Err(TrunkError::new(
                Code::RedoStale,
                "HEAD has moved since the undo; refusing to redo onto unrelated history",
            ));
        };
        let missing = || {
            TrunkError::new(
                Code::RedoMissing,
                "The commit this redo restores is no longer in the repository",
            )
        };
        let Ok(undone_oid) = git2::Oid::from_str(request.undone_oid) else {
            return Err(missing());
        };
        let undone = match repo.find_commit(undone_oid) {
            Ok(commit) => commit,
            Err(e) if e.code() == git2::ErrorCode::NotFound => return Err(missing()),
            Err(e) => return Err(e.into()),
        };
        // An undo from here took back a commit whose one parent is HEAD. Restoring
        // any other commit would move the branch to history the user never made on it.
        if !undone.parent_ids().eq([current]) {
            return Err(TrunkError::new(
                Code::RedoStale,
                "This redo names no commit made on top of HEAD",
            ));
        }
        let undone_hex = undone.id().to_string();

        // The inverse of the undo's soft reset: HEAD returns to the same commit, and
        // the index and files stay as the user left them, so anything staged since
        // the undo is still staged, on top of it. The `--` keeps a file that happens
        // to be named like the oid from being read as a path.
        run_reflogged_reset(
            repo_dir,
            REDO_ACTION,
            &["--soft", &undone_hex, "--"],
            Code::RedoError,
        )
    })
}

/// A redo as its caller names it. The three are all strings, so they travel as
/// named fields: passed positionally, a swapped pair would still compile.
pub struct RedoRequest<'a> {
    /// The commit the undo took back.
    pub undone_oid: &'a str,
    /// Where the undo left HEAD.
    pub expected_head_oid: &'a str,
    /// The repository the undo ran in.
    pub expected_path: &'a str,
}

#[cfg(test)]
mod tests;
