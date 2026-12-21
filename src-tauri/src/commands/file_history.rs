use tauri::{AppHandle, Runtime, State};
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::TrunkError;
use trunk_git::line_origin::{OriginOptions, Refusal};
use trunk_git::press::MAX_RANGES;
use trunk_git::revision_files::{RevisionFile, files_at};

use super::blame::{in_turn, shown_id_of, shown_of};
use super::review::blocking_store;
use crate::file_history::{FileHistory, FileHistoryQuery};
use crate::history_press::{
    FileStart, HistoryPress, LineSpan, Named, PinnedLines, PressQuery, below, file_starts, press_of,
};
use crate::line_credit::side_of;
use crate::line_history::{LineHistory, LineHistoryQuery};
use crate::state::{RepoState, ReviewStoreState};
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

/// What a press on lines `first` to `last` of `file_path` follows, as the view's
/// `side` shows it.
///
/// It follows the uncommitted changes that wrote or replaced them, and the history
/// starts below the newest commit. `ignore_whitespace` and `shown_id` are
/// as [`super::blame::line_credits`] takes them. `drawn`, the text the view drew for
/// one line, asks for that line's trail, for a press on its characters.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when
/// `side` or `shown_id` is not an object id, `blame_rev` when `side` shows no file,
/// `blame_timeout` when the press runs past [`crate::line_credit::PRESS_DEADLINE`],
/// `spawn_error` when the blocking task cannot be joined, and otherwise what
/// [`crate::history_press::press_of`] returns. Presses on one repository run one at
/// a time.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn history_press<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    side: RevSpec,
    file_path: GitPath,
    first: u32,
    last: u32,
    ignore_whitespace: bool,
    shown_id: Option<String>,
    drawn: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<HistoryPress, String> {
    // The line origin walks paths as text, so no version of a path git holds as
    // bytes can be walked.
    let GitPath::Text(file_path) = file_path else {
        return Ok(HistoryPress::Refused {
            reason: Refusal::PathNotUtf8,
        });
    };
    let side = side_of(&side).map_err(|e| e.to_json())?;
    let shown_id = shown_id_of(shown_id.as_deref())?;
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();

    let press = async {
        let shown = shown_of(&activity, &path, &dir, side, &state, &store, &app).await?;
        let query = PressQuery {
            shown,
            path: file_path,
            lines: first..=last,
            shown_id,
            origin: OriginOptions { ignore_whitespace },
            drawn,
        };
        let dir = dir.clone();
        blocking_store(&activity, move || press_of(&dir, &query)).await
    };
    in_turn(&dir, "Following these lines", press).await
}

/// The commits and paths File history of `file_path`, as the view's `side` shows
/// it, reads from. An empty list means nothing below the side was ever committed.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when
/// `side` is not an object id, `blame_rev` when `side` shows no file, `invalid_path`
/// for a path inside Git's own directory, `blame_timeout` when reading runs past
/// [`crate::line_credit::PRESS_DEADLINE`], `spawn_error` when the blocking task
/// cannot be joined, and otherwise what
/// [`crate::history_press::below`] and [`crate::history_press::file_starts`] return.
#[tauri::command]
pub async fn file_history_starts<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    side: RevSpec,
    file_path: GitPath,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Vec<Named<FileStart>>, String> {
    let side = side_of(&side).map_err(|e| e.to_json())?;
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();

    let starts = async {
        let shown = shown_of(&activity, &path, &dir, side, &state, &store, &app).await?;
        let below = {
            let dir = dir.clone();
            blocking_store(&activity, move || below(&dir, shown, file_path.as_ref())).await?
        };
        file_starts(&dir, below).await.map_err(|e| e.to_json())
    };
    in_turn(&dir, "Finding where this file's history starts", starts).await
}

/// Where the `ordinal`-th occurrence of a current-file comment's `block` sits in the
/// working tree's `file_path` now, with the id of the version that one read found.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `blame_timeout` when
/// reading runs past [`crate::line_credit::PRESS_DEADLINE`], `spawn_error` when the
/// blocking task cannot be joined, and otherwise what
/// [`crate::history_press::pinned_lines`] returns.
#[tauri::command]
pub async fn pinned_lines(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    block: String,
    ordinal: u32,
    state: State<'_, RepoState>,
) -> Result<PinnedLines, String> {
    let dir = state
        .snapshot()
        .path_for(&path)
        .map_err(|e| e.to_json())?
        .to_path_buf();

    let located = {
        let dir = dir.clone();
        blocking_store(&activity, move || {
            crate::history_press::pinned_lines(&dir, &file_path, &block, ordinal)
        })
    };
    in_turn(&dir, "Finding the lines this comment is on", located).await
}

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
    use trunk_git::press::MAX_RANGES;

    use super::followed;
    use crate::history_press::LineSpan;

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
