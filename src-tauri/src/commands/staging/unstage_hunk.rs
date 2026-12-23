use tauri::State;
use trunk_git::diff::DiffRequestOptions;
use trunk_git::error::TrunkError;
use trunk_git::staging::{self, LineActionOutcome, LineSelection};

use super::on_repository;
use crate::shown_hunk::ShownHunk;
use crate::state::RepoState;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn unstage_hunk(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    hunk: ShownHunk,
    options: Option<DiffRequestOptions>,
    state: State<'_, RepoState>,
) -> Result<LineActionOutcome, TrunkError> {
    let options = options.unwrap_or_default();

    on_repository::run(&activity, &state, path, move |repo| {
        staging::unstage_lines(
            repo,
            file_path.as_bytes(),
            |now| hunk.matches(now),
            LineSelection::WholeHunk,
            &options,
        )
    })
    .await
}
