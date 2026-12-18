use tauri::State;
use trunk_git::error::TrunkError;

use crate::blame::{Blame, BlameQuery, blame};
use crate::state::RepoState;
use crate::types::GitPath;

/// Blames lines `first` to `last` of `file_path` as it stood at `commit`.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when `commit`
/// is not an object id, and otherwise what [`blame`] returns.
#[tauri::command]
pub async fn blame_lines(
    _activity: crate::activity::Activity,
    path: String,
    commit: String,
    file_path: GitPath,
    first: u32,
    last: u32,
    state: State<'_, RepoState>,
) -> Result<Blame, String> {
    let commit = git2::Oid::from_str(&commit)
        .map_err(|e| TrunkError::new("invalid_oid", e.to_string()).to_json())?;
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();
    let query = BlameQuery {
        commit,
        path: file_path.as_ref(),
        lines: first..=last,
    };

    blame(&dir, &query).await.map_err(|e| e.to_json())
}
