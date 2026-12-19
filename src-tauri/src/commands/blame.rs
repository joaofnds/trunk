use tauri::State;
use trunk_git::blob_reader::RevSpec;

use crate::blame::{Blame, BlameQuery, BlameRev, Detection, IgnoreLists, blame, ignore_lists_in};
use crate::state::RepoState;
use crate::types::GitPath;
use trunk_git::error::TrunkError;

/// Blames lines `first` to `last` of `file_path` as `rev` holds it, passing over the
/// commits `ignore_lists` name and looking past the changes `detection` names.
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
    ignore_lists: IgnoreLists,
    detection: Detection,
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
        ignore_lists,
        detection,
    };

    blame(&dir, &query).await.map_err(|e| e.to_json())
}

/// The ignore lists the repository at `path` has, so the reader can choose which
/// apply.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `spawn_error` when the
/// blocking task cannot be joined, and otherwise what [`ignore_lists_in`] returns.
#[tauri::command]
pub async fn blame_ignore_lists(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<IgnoreLists, String> {
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();

    activity
        .spawn_blocking(move || ignore_lists_in(&dir))
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}
