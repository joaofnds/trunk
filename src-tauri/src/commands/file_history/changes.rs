use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::history_start::HistoryStart;

use super::PAGE;
use crate::history::file_history::page::Page;
use crate::history::file_history::{FileHistory, FileHistoryQuery};
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn file_history(
    _activity: crate::activity::Activity,
    path: RepoPath,
    commit: CommitId,
    file_path: GitPath,
    skip: u32,
    state: State<'_, RepoState>,
) -> Result<FileHistory, TrunkError> {
    let dir = state.snapshot().path_for(&path)?.to_path_buf();
    let query = FileHistoryQuery {
        start: HistoryStart::new(commit, file_path),
        page: Page { skip, limit: PAGE },
    };

    crate::history::file_history::file_history(&dir, &query).await
}
