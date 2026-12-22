mod commit;
mod compare;
mod current_file;
mod file_diff;
mod highlighting;
mod side_content;
mod working;

use super::on_repository;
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
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_tracked_files(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<Vec<TrackedFile>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        tracked_files(&repos.open(&path)?)
    })
    .await
}
