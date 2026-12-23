use tauri::{AppHandle, Runtime, State};
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::TrunkError;
use trunk_git::line_origin::{OriginOptions, Refusal};

use super::on_repository::blocking;
use super::shown_side::{shown_id_of, shown_of};
use crate::blame::line_credit::{CreditQuery, LineCredits, credit};
use crate::blame::{Detection, IgnoreLists, RememberedBlames};
use crate::git_path::GitPath;
use crate::press_turn::in_turn;
use crate::shown_lines::ShownLines;
use crate::shown_side::Side;
use crate::state::RepoState;

/// Who wrote lines `first` to `last` of `file_path` as the view's `side` shows it.
///
/// A line's credit is the commit the user's git blames, or the uncommitted change
/// that wrote it. `ignore_whitespace` is the whitespace setting of the diffs the
/// view draws, and `shown_id` the id of the version it drew, when it knows it.
/// Presses on one repository run one at a time, each within the deadline of [`in_turn`].
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `invalid_oid` when
/// `shown_id` is not an object id, `blame_rev` when `side` shows no file,
/// `blame_timeout` when the press runs past its deadline, `spawn_error` when the
/// blocking task cannot be joined, and otherwise what [`ShownLines::origins`] and [`credit`]
/// return.
#[tauri::command]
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
    remembered: State<'_, RememberedBlames>,
    app: AppHandle<R>,
) -> Result<LineCredits, TrunkError> {
    // Trunk's line origin walks paths as text. A path git holds as bytes is
    // refused on every side, as no version of it can be walked.
    let GitPath::Text(file_path) = file_path else {
        return Ok(LineCredits::Refused {
            reason: Refusal::PathNotUtf8,
        });
    };
    let side = Side::try_from(side)?;
    let shown_id = shown_id_of(shown_id.as_deref())?;
    let dir = state.snapshot().path_for(&path)?.to_path_buf();

    let press = async {
        let shown = shown_of(&activity, &path, &dir, side, &app).await?;
        let query = CreditQuery {
            shown: ShownLines {
                shown,
                path: file_path,
                lines: first..=last,
                shown_id,
                origin: OriginOptions { ignore_whitespace },
            },
            ignore_lists,
            detection,
        };

        let origins = {
            let (dir, shown) = (dir.clone(), query.shown.clone());
            blocking(&activity, move || shown.origins(&dir)).await?
        };
        match origins {
            Ok(origins) => credit(&remembered, &dir, &query, origins).await,
            Err(reason) => Ok(LineCredits::Refused { reason }),
        }
    };
    in_turn(&dir, "Reading who wrote these lines", press).await
}
