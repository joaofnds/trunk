use std::path::Path;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, stale};

use super::repo_reviews::RepoReviews;
use super::rewrites::follow_rewritten_commits;
use crate::state::CommitCache;

/// Recompute this repo's thread staleness, announcing the result only when a
/// thread's value actually moved.
///
/// The frontend calls this once when it starts showing a repository, and from
/// its own `repo-changed` handler after that. Nothing on the
/// Rust side consumes that event, and the two existing seams are both wrong for
/// it: `list_threads` is never reached by a filesystem change, and `sweep_once`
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

/// Which of a recheck's changes every window is told of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Announce {
    Every,
    Follows,
}

/// Follow rewritten commits against the graph published now, then run
/// `recompute`, announcing what `announce` names.
///
/// A follow failure is not the recheck's failure, since the stale markers do
/// not depend on it, so it is reported to stderr and the recompute still runs.
/// A follow that committed is announced even when the recompute then fails.
async fn follow_then_recompute<R: Runtime>(
    activity: &crate::activity::Activity,
    app: &AppHandle<R>,
    path: String,
    recompute: fn(&Store, &Path) -> Result<usize, TrunkError>,
    announce: Announce,
) -> Result<usize, TrunkError> {
    let repo_reviews = RepoReviews::open(activity, app, &path).await?;

    let handle = app.clone();
    let (followed, changed) = repo_reviews
        .run(move |store, repo| {
            let cache = handle.state::<CommitCache>();
            let published = cache.snapshot(&path);
            let followed = follow_rewritten_commits(store, repo, &path, published.as_ref(), &cache)
                .unwrap_or_else(|error| {
                    eprintln!("following rewritten commits failed: {}", error.message);
                    0
                });
            Ok((followed, recompute(store, repo)))
        })
        .await?;
    let marked = matches!(changed, Ok(count) if count > 0);
    if followed > 0 || (announce == Announce::Every && marked) {
        repo_reviews.announce();
    }

    changed
}

/// Refresh real commit availability after a refs-only event. The requesting view
/// reads the result directly, avoiding a broad review event and file resolution.
///
/// Rewritten commits are followed first, as in `refresh_thread_staleness`, and
/// a follow is announced, since it moves threads the view has not asked about.
///
/// # Errors
/// Returns a store, repository or blocking-task error.
#[tauri::command]
pub async fn refresh_thread_ref_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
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
