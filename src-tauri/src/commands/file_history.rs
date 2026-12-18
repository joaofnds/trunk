use tauri::State;
use trunk_git::error::TrunkError;

use crate::file_history::{FileHistory, FileHistoryQuery};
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
