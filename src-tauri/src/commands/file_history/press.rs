use tauri::{AppHandle, Runtime, State};
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::TrunkError;
use trunk_git::line_origin::{OriginOptions, Refusal};
use trunk_git::object_id::ObjectId;

use crate::commands::on_repository::blocking;
use crate::commands::shown_side::shown_of;
use crate::file_history::press::{HistoryPress, press_of};
use crate::git_path::GitPath;
use crate::press_turn::in_turn;
use crate::repo_path::RepoPath;
use crate::shown_lines::ShownLines;
use crate::shown_side::Side;
use crate::state::RepoState;

/// What a press on lines `first` to `last` of `file_path` follows, as the view's
/// `side` shows it.
///
/// It follows the uncommitted changes that wrote or replaced them, and the history
/// starts below the newest commit. `ignore_whitespace` and `shown_id` are
/// as [`crate::commands::blame::line_credits`] takes them.
#[tauri::command]
pub(crate) async fn history_press<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    side: RevSpec,
    file_path: GitPath,
    first: u32,
    last: u32,
    ignore_whitespace: bool,
    shown_id: Option<ObjectId>,
    state: State<'_, RepoState>,
    app: AppHandle<R>,
) -> Result<HistoryPress, TrunkError> {
    // The line origin walks paths as text, so no version of a path git holds as
    // bytes can be walked.
    let GitPath::Text(file_path) = file_path else {
        return Ok(HistoryPress::Refused {
            reason: Refusal::PathNotUtf8,
        });
    };
    let side = Side::try_from(side)?;
    let dir = state.snapshot().path_for(&path)?.to_path_buf();

    let press = async {
        let shown = shown_of(&activity, &path, &dir, side, &app).await?;
        let lines = ShownLines {
            shown,
            path: file_path,
            lines: first..=last,
            shown_id,
            origin: OriginOptions { ignore_whitespace },
        };
        let dir = dir.clone();
        blocking(&activity, move || press_of(&dir, &lines)).await
    };
    in_turn(&dir, "Following these lines", press).await
}
