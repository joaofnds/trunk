use tauri::State;
use trunk_git::error::TrunkError;

use super::repo_reviews::canonical_of;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

/// The canonical path the backend keys this repository's reviews by.
///
/// `reviews-changed` carries that path, and the frontend, which cannot
/// canonicalize one itself, compares the two.
#[tauri::command]
pub(crate) async fn canonical_repo_path(
    _activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<String, TrunkError> {
    let canonical = canonical_of(&path, &state.snapshot())?;

    Ok(canonical.to_string_lossy().into_owned())
}
