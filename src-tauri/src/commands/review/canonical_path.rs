use tauri::State;
use trunk_git::error::TrunkError;

use super::repo_reviews::canonical_of;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

/// `reviews-changed` carries this path, and the frontend, which cannot canonicalize one
/// itself, compares the two.
#[tauri::command]
pub(crate) async fn canonical_repo_path(
    activity: crate::activity::Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<String, TrunkError> {
    let open_repos = state.snapshot();
    let canonical = activity
        .run_blocking(move || canonical_of(&path, &open_repos))
        .await?;

    Ok(canonical.to_string_lossy().into_owned())
}
