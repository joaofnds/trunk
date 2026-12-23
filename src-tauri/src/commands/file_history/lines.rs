use std::ops::RangeInclusive;

use tauri::State;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::history_start::HistoryStart;

use super::PAGE;
use crate::file_history::line_history::{LineHistory, LineHistoryQuery};
use crate::file_history::page::Page;
use crate::file_history::press::LineSpan;
use crate::git_path::GitPath;
use crate::state::RepoState;

/// One page of the changes to the block of `file_path`'s `lines`, numbered from 1 in
/// `commit`, from `commit` back through the file's renames, after the `skip` newest
/// changes that earlier pages showed.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_range` when `lines`
/// starts at 0 or ends before it starts, and otherwise what
/// [`crate::file_history::line_history::line_history`] returns.
#[tauri::command]
pub async fn line_history(
    _activity: crate::activity::Activity,
    path: String,
    commit: CommitId,
    file_path: GitPath,
    lines: LineSpan,
    skip: u32,
    state: State<'_, RepoState>,
) -> Result<LineHistory, TrunkError> {
    let lines = followed(lines)?;
    let dir = state.snapshot().path_for(&path)?.to_path_buf();
    let query = LineHistoryQuery {
        start: HistoryStart::new(commit, file_path.as_ref()),
        lines,
        page: Page { skip, limit: PAGE },
    };

    crate::file_history::line_history::line_history(&dir, &query).await
}

fn followed(span: LineSpan) -> Result<RangeInclusive<u32>, TrunkError> {
    if span.first == 0 || span.last < span.first {
        return Err(TrunkError::new(
            Code::InvalidRange,
            "A line history follows lines numbered from 1, the last at or after the first.",
        ));
    }

    Ok(span.first..=span.last)
}

#[cfg(test)]
mod tests;
