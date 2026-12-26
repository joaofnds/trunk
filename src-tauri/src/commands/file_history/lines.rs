use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::history_start::HistoryStart;
use trunk_git::line_span::LineSpan;

use super::PAGE;
use crate::history::file_history::line_history::{LineHistory, LineHistoryQuery};
use crate::history::file_history::page::Page;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn line_history(
    _activity: crate::activity::Activity,
    path: RepoPath,
    commit: CommitId,
    file_path: GitPath,
    lines: LineSpan,
    skip: u32,
    state: State<'_, RepoState>,
) -> Result<LineHistory, TrunkError> {
    let dir = state.snapshot().path_for(&path)?.to_path_buf();
    let query = LineHistoryQuery {
        start: HistoryStart::new(commit, file_path),
        lines,
        page: Page { skip, limit: PAGE },
    };

    crate::history::file_history::line_history::line_history(&dir, &query).await
}
