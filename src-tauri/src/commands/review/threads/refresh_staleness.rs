use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::stale;

use super::recheck::{Announce, follow_then_recompute};

/// Recompute this repo's thread staleness, announcing the result only when a
/// thread's value actually moved.
///
/// The frontend calls this once when it starts showing a repository, and from
/// its own `repo-changed` handler after that. Nothing on the
/// Rust side consumes that event, and the two existing seams are both wrong for
/// it: `read_reviews` is never reached by a filesystem change, and `sweep_once`
/// runs at most once per process, so a recompute built to its shape would
/// freeze the flag at whatever it was when the app started.
///
/// A thread may name a commit that left the graph without the graph changing,
/// such as an unsent draft submitted on it, so the pass follows rewritten
/// commits first, against the graph published now.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn refresh_thread_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<usize, TrunkError> {
    follow_then_recompute(&activity, &app, path, stale::recompute, Announce::Every).await
}
