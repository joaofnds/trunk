use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::revision_files::{RevisionFile, files_at};

use crate::file_history::{FileHistory, FileHistoryQuery};
use crate::line_history::{LineHistory, LineHistoryQuery};
use crate::state::RepoState;
use crate::types::GitPath;

const PAGE: u32 = 100;

/// One page of `file_path`'s changes from `commit` back, following its renames, after
/// the `skip` newest changes that earlier pages showed.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when `commit`
/// is not an object id, and otherwise what [`crate::file_history::file_history`] returns.
#[tauri::command]
pub async fn file_history(
    _activity: crate::activity::Activity,
    path: String,
    commit: String,
    file_path: GitPath,
    skip: u32,
    state: State<'_, RepoState>,
) -> Result<FileHistory, String> {
    let commit = git2::Oid::from_str(&commit)
        .map_err(|e| TrunkError::new("invalid_oid", e.to_string()).to_json())?;
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();
    let query = FileHistoryQuery {
        commit,
        path: file_path.as_ref(),
        skip,
        limit: PAGE,
    };

    crate::file_history::file_history(&dir, &query)
        .await
        .map_err(|e| e.to_json())
}

/// One page of the changes to lines `first` through `last` of `file_path`, numbered
/// from 1 in `commit`, from `commit` back through the file's renames, after the `skip`
/// newest changes that earlier pages showed.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when `commit`
/// is not an object id, and otherwise what [`crate::line_history::line_history`] returns.
#[tauri::command]
pub async fn line_history(
    _activity: crate::activity::Activity,
    path: String,
    commit: String,
    file_path: GitPath,
    first: u32,
    last: u32,
    skip: u32,
    state: State<'_, RepoState>,
) -> Result<LineHistory, String> {
    let commit = git2::Oid::from_str(&commit)
        .map_err(|e| TrunkError::new("invalid_oid", e.to_string()).to_json())?;
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();
    let query = LineHistoryQuery {
        commit,
        path: file_path.as_ref(),
        first,
        last,
        skip,
        limit: PAGE,
    };

    crate::line_history::line_history(&dir, &query)
        .await
        .map_err(|e| e.to_json())
}

/// Every file the tree of `commit` holds, for choosing which file's history to read
/// from that commit back.
///
/// # Errors
///
/// Returns `invalid_oid` when `commit` is not an object id, `not_open` when `path`
/// names no open repository, the git error when `commit` names no commit, and
/// `spawn_error` when the blocking task cannot be joined.
#[tauri::command]
pub async fn list_revision_files(
    activity: crate::activity::Activity,
    path: String,
    commit: String,
    state: State<'_, RepoState>,
) -> Result<Vec<RevisionFile>, String> {
    let commit = git2::Oid::from_str(&commit)
        .map_err(|e| TrunkError::new("invalid_oid", e.to_string()).to_json())?;
    let state_map = state.snapshot();

    activity
        .spawn_blocking(move || {
            let repo = state_map.open(&path)?;
            files_at(&repo, commit)
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}
