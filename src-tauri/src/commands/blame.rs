use tauri::State;
use trunk_git::blob_reader::RevSpec;

use crate::blame::{Blame, BlameQuery, BlameRev, blame};
use crate::state::RepoState;
use crate::types::GitPath;

/// Blames lines `first` to `last` of `file_path` as `rev` holds it.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when `rev`
/// names a commit by something that is not an object id, `blame_rev` when `rev` is
/// no version blame reads, and otherwise what [`blame`] returns.
#[tauri::command]
pub async fn blame_lines(
    _activity: crate::activity::Activity,
    path: String,
    rev: RevSpec,
    file_path: GitPath,
    first: u32,
    last: u32,
    state: State<'_, RepoState>,
) -> Result<Blame, String> {
    let rev = BlameRev::try_from(rev).map_err(|e| e.to_json())?;
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();
    let query = BlameQuery {
        rev,
        path: file_path.as_ref(),
        lines: first..=last,
    };

    blame(&dir, &query).await.map_err(|e| e.to_json())
}
