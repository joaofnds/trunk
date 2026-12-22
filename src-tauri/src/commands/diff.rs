mod commit;
mod compare;
mod current_file;
mod file_diff;
mod highlighting;
mod side_content;
mod working;

use tauri::State;
use trunk_git::error::TrunkError;
use trunk_git::tracked_files::{TrackedFile, tracked_files};

pub use commit::*;
pub use compare::*;
pub use current_file::*;
pub use highlighting::enrich_file_diffs;
pub use side_content::SideContent;
pub use working::*;

use crate::state::RepoState;

/// List this repository's tracked files, marking the ones a pending change touches.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn list_tracked_files(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Vec<TrackedFile>, String> {
    let state_map = state.snapshot();
    activity
        .spawn_blocking(move || {
            let repo = state_map.open(&path)?;
            tracked_files(&repo)
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}
