use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::stale;

use super::recheck::{Announce, follow_then_recompute};
use crate::repo_path::RepoPath;

/// Refresh real commit availability after a refs-only event. The requesting view
/// reads the result directly, avoiding a broad review event and file resolution.
///
/// Rewritten commits are followed first, as in `refresh_thread_staleness`, and
/// a follow is announced, since it moves threads the view has not asked about.
#[tauri::command]
pub(crate) async fn refresh_thread_ref_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<usize, TrunkError> {
    follow_then_recompute(
        &activity,
        &app,
        path,
        stale::recompute_refs,
        Announce::Follows,
    )
    .await
}
