use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::history_start::HistoryStart;

use super::PAGE;
use crate::file_history::page::Page;
use crate::file_history::{FileHistory, FileHistoryQuery};
use crate::git_path::GitPath;
use crate::state::RepoState;

/// One page of `file_path`'s changes from `commit` back, following its renames, after
/// the `skip` newest changes that earlier pages showed.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and otherwise what
/// [`crate::file_history::file_history`] returns.
#[tauri::command]
pub async fn file_history(
    _activity: crate::activity::Activity,
    path: String,
    commit: CommitId,
    file_path: GitPath,
    skip: u32,
    state: State<'_, RepoState>,
) -> Result<FileHistory, TrunkError> {
    let dir = state.snapshot().path_for(&path)?.to_path_buf();
    let query = FileHistoryQuery {
        start: HistoryStart::new(commit, file_path.as_ref()),
        since: None,
        page: Page { skip, limit: PAGE },
    };

    crate::file_history::file_history(&dir, &query).await
}
