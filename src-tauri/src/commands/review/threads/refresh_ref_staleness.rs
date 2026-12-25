use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::stale;

use super::recheck::{Announce, follow_then_recompute};
use crate::repo_path::RepoPath;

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
