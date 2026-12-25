use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::stale;

use super::recheck::{Announce, follow_then_recompute};
use crate::repo_path::RepoPath;

/// A thread may name a commit that left the graph without the graph changing, such as an
/// unsent draft submitted on it, so the pass follows rewritten commits first, against the
/// graph published now.
#[tauri::command]
pub(crate) async fn refresh_thread_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<usize, TrunkError> {
    follow_then_recompute(&activity, &app, path, stale::recompute, Announce::Every).await
}
