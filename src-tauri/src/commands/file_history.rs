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

/// One page of the changes to `ranges` of `file_path`'s lines, numbered from 1 in
/// `commit`, from `commit` back through the file's renames, after the `skip` newest
/// changes that earlier pages showed.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when `commit`
/// is not an object id, `invalid_range` when `ranges` is empty or holds a range that
/// starts at 0 or ends before it starts, and otherwise what
/// [`crate::line_history::line_history`] returns.
#[tauri::command]
pub async fn line_history(
    _activity: crate::activity::Activity,
    path: String,
    commit: String,
    file_path: GitPath,
    ranges: Vec<LineSpan>,
    skip: u32,
    state: State<'_, RepoState>,
) -> Result<LineHistory, String> {
    let commit = git2::Oid::from_str(&commit)
        .map_err(|e| TrunkError::new("invalid_oid", e.to_string()).to_json())?;
    let ranges = followed(&ranges).map_err(|e| e.to_json())?;
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();
    let query = LineHistoryQuery {
        commit,
        path: file_path.as_ref(),
        ranges: &ranges,
        skip,
        limit: PAGE,
    };

    crate::line_history::line_history(&dir, &query)
        .await
        .map_err(|e| e.to_json())
}

/// A run of a file's lines, numbered from 1, the first and the last included.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct LineSpan {
    first: u32,
    last: u32,
}

/// The most ranges one history follows, which bounds the arguments one git run gets.
const MAX_RANGES: usize = 256;

fn followed(spans: &[LineSpan]) -> Result<Vec<std::ops::RangeInclusive<u32>>, TrunkError> {
    if spans.is_empty()
        || spans.len() > MAX_RANGES
        || spans
            .iter()
            .any(|span| span.first == 0 || span.last < span.first)
    {
        return Err(TrunkError::new(
            "invalid_range",
            format!(
                "A line history needs 1 to {MAX_RANGES} ranges, each numbered from 1 and ending at or after its start."
            ),
        ));
    }
    Ok(spans.iter().map(|span| span.first..=span.last).collect())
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

#[cfg(test)]
mod tests {
    use super::{LineSpan, MAX_RANGES, followed};

    const fn span(first: u32, last: u32) -> LineSpan {
        LineSpan { first, last }
    }

    fn refusal(spans: &[LineSpan]) -> String {
        followed(spans).unwrap_err().code
    }

    #[test]
    fn follows_each_span_as_a_range() {
        assert_eq!(followed(&[span(1, 1), span(3, 5)]).unwrap(), [1..=1, 3..=5]);
    }

    #[test]
    fn follows_as_many_spans_as_one_run_takes() {
        assert_eq!(
            followed(&[span(1, 1); MAX_RANGES]).unwrap().len(),
            MAX_RANGES
        );
    }

    #[test]
    fn refuses_no_span() {
        assert_eq!(refusal(&[]), "invalid_range");
    }

    #[test]
    fn refuses_more_spans_than_one_run_takes() {
        assert_eq!(refusal(&[span(1, 1); MAX_RANGES + 1]), "invalid_range");
    }

    #[test]
    fn refuses_a_span_from_line_zero() {
        assert_eq!(refusal(&[span(1, 1), span(0, 2)]), "invalid_range");
    }

    #[test]
    fn refuses_a_span_that_ends_before_it_starts() {
        assert_eq!(refusal(&[span(3, 2)]), "invalid_range");
    }
}
