use std::path::Path;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::Store;

use crate::commands::review::repo_reviews::RepoReviews;
use crate::commands::review::rewrites::follow_rewritten_commits;
use crate::repo_path::RepoPath;
use crate::state::CommitCache;

/// Which of a recheck's changes every window is told of.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Announce {
    Every,
    Follows,
}

/// Follow rewritten commits against the graph published now, then run
/// `recompute`, announcing what `announce` names.
///
/// A follow failure is not the recheck's failure, since the stale markers do
/// not depend on it, so it is reported to stderr and the recompute still runs.
/// A follow that committed is announced even when the recompute then fails.
pub(super) async fn follow_then_recompute<R: Runtime>(
    activity: &crate::activity::Activity,
    app: &AppHandle<R>,
    path: RepoPath,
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
