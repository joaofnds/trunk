use tauri::{AppHandle, Runtime, State};
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::TrunkError;

use crate::commands::on_repository::blocking;
use crate::commands::shown_side::shown_of;
use crate::git_path::GitPath;
use crate::history_press::{FileStart, below, file_starts};
use crate::press_turn::in_turn;
use crate::shown_side::Side;
use crate::state::RepoState;

/// The commits and paths File history of `file_path`, as the view's `side` shows
/// it, reads from, each with the change a commit's side shows. An empty list means
/// nothing below the side was ever committed.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, `blame_rev` when `side`
/// shows no file, `invalid_path` for a path inside Git's own directory, `blame_timeout` when reading runs past
/// the deadline of [`in_turn`], `spawn_error` when the blocking task
/// cannot be joined, and otherwise what
/// [`crate::history_press::below`] and [`crate::history_press::file_starts`] return.
#[tauri::command]
pub async fn file_history_starts<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    side: RevSpec,
    file_path: GitPath,
    state: State<'_, RepoState>,
    app: AppHandle<R>,
) -> Result<Vec<FileStart>, TrunkError> {
    let side = Side::try_from(side)?;
    let dir = state.snapshot().path_for(&path)?.to_path_buf();

    let starts = async {
        let shown = shown_of(&activity, &path, &dir, side, &app).await?;
        let below = {
            let dir = dir.clone();
            blocking(&activity, move || below(&dir, shown, file_path.as_ref())).await?
        };
        file_starts(&dir, below).await
    };
    in_turn(&dir, "Finding where this file's history starts", starts).await
}
