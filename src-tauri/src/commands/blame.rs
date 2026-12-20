use std::path::Path;

use tauri::{AppHandle, Runtime, State};
use trunk_git::blob_reader::RevSpec;
use trunk_git::line_origin::{OriginOptions, Refusal};
use trunk_git::shown_file::ShownFile;

use super::review::blocking_store;
use crate::blame::{Detection, IgnoreLists, ignore_lists_in};
use crate::line_credit::{
    CreditQuery, LineCredits, PRESS_DEADLINE, Side, credit, origins_of, press_turn, shown_commit,
    side_of,
};
use crate::state::{RepoState, ReviewStoreState};
use crate::types::GitPath;
use trunk_git::error::TrunkError;

/// Who wrote lines `first` to `last` of `file_path` as the view's `side` shows it.
///
/// A line's credit is the commit the user's git blames, or the uncommitted change
/// that wrote it. `ignore_whitespace` is the whitespace setting of the diffs the
/// view draws, and `shown_id` the id of the version it drew, when it knows it.
/// Presses on one repository run one at a time, each within [`PRESS_DEADLINE`].
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when
/// `side` or `shown_id` is not an object id, `blame_rev` when `side` shows no file,
/// `blame_timeout` when the press runs past its deadline, `spawn_error` when the
/// blocking task cannot be joined, and otherwise what [`origins_of`] and [`credit`]
/// return.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn line_credits<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    side: RevSpec,
    file_path: GitPath,
    first: u32,
    last: u32,
    ignore_whitespace: bool,
    shown_id: Option<String>,
    ignore_lists: IgnoreLists,
    detection: Detection,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<LineCredits, String> {
    // Trunk's line origin walks paths as text. A path git holds as bytes is
    // refused on every side, as no version of it can be walked.
    let GitPath::Text(file_path) = file_path else {
        return Ok(LineCredits::Refused {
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
        let query = CreditQuery {
            shown,
            path: file_path,
            lines: first..=last,
            shown_id,
            origin: OriginOptions { ignore_whitespace },
            ignore_lists,
            detection,
        };

        let origins = {
            let (dir, query) = (dir.clone(), query.clone());
            blocking_store(&activity, move || origins_of(&dir, &query)).await?
        };
        match origins {
            Ok(origins) => credit(&dir, &query, origins).await.map_err(|e| e.to_json()),
            Err(reason) => Ok(LineCredits::Refused { reason }),
        }
    };
    in_turn(&dir, "Reading who wrote these lines", press).await
}

/// Runs `press` in the repository at `dir`'s turn, within [`PRESS_DEADLINE`], so a
/// served window cannot start presses without bound. `doing` names the press in
/// the timeout's message.
///
/// # Errors
///
/// Returns `blame_timeout` when `press` runs past the deadline, and otherwise what
/// `press` returns. A blocking task `press` waits on runs on to its end, so the turn
/// is what bounds how many run at once.
pub(super) async fn in_turn<T>(
    dir: &Path,
    doing: &str,
    press: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let turn = press_turn(dir);
    let _turn = turn.lock().await;
    tokio::time::timeout(PRESS_DEADLINE, press)
        .await
        .unwrap_or_else(|_| {
            Err(TrunkError::new(
                "blame_timeout",
                format!(
                    "{doing} ran past {} seconds and was stopped.",
                    PRESS_DEADLINE.as_secs()
                ),
            )
            .to_json())
        })
}

/// The version id a view says it drew, when it says one.
///
/// # Errors
///
/// Returns `invalid_oid` when `shown_id` is not an object id.
pub(super) fn shown_id_of(shown_id: Option<&str>) -> Result<Option<git2::Oid>, String> {
    shown_id
        .map(|id| {
            git2::Oid::from_str(id).map_err(|_| {
                TrunkError::new("invalid_oid", format!("Not an object id: {id}")).to_json()
            })
        })
        .transpose()
}

/// The file `side` shows: a stash or a review's snapshot where the commit it names
/// is one, read from the repository at `dir` that the window opened as `path`.
///
/// # Errors
///
/// Returns what the review store and [`shown_commit`] return.
pub(super) async fn shown_of<R: Runtime>(
    activity: &crate::activity::Activity,
    path: &str,
    dir: &Path,
    side: Side,
    state: &RepoState,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
) -> Result<ShownFile, String> {
    match side {
        Side::Shown(shown) => Ok(shown),
        Side::Commit(oid) => {
            let provenance =
                super::review::provenance(activity, path, state, store, app, oid).await?;
            let dir = dir.to_path_buf();
            blocking_store(activity, move || shown_commit(&dir, oid, provenance)).await
        }
    }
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
