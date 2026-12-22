use std::path::Path;
use std::sync::Arc;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::Store;

use super::repo_store::{blocking_store, emit_reviews_changed, open_store};
use crate::state::{CommitCache, ReviewStoreState};

/// Move threads off the commits a rewrite replaced, onto their copies.
///
/// The copies come from the history `published` captured. Nothing moves before
/// a graph is published, since only a capture says which commits left it, and
/// nothing moves once `cache` holds a newer history than `published`, checked
/// inside the store write: a follow decided on an older capture would take a
/// thread off a copy a newer follow moved it to, back onto the commit the
/// rewrite replaced.
///
/// # Errors
///
/// Returns the git error when the repository will not open or a commit will
/// not read, and the store error when the write fails.
pub fn follow_rewritten_commits(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    published: Option<&trunk_git::graph_input::GraphSnapshot>,
    cache: &CommitCache,
) -> Result<usize, TrunkError> {
    let Some(published) = published else {
        return Ok(0);
    };

    let repo = git2::Repository::open(repo_path)?;
    trunk_review::reviewdb::follow::follow_while(
        store,
        canonical,
        &repo,
        published.captured_commits(),
        trunk_review::reviewdb::now_secs(),
        || {
            cache
                .snapshot(repo_path)
                .is_some_and(|now| now.same_history_as(published))
        },
    )
}

/// Run the follow step whenever a graph publication replaces a repository's
/// history, so a rebase run in a terminal moves its threads as soon as Trunk
/// sees the rewritten graph, with no later event needed.
///
/// # Panics
///
/// Panics when the commit cache's observer lock is poisoned.
pub fn follow_on_publication<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let observer: crate::state::PublicationObserver = Arc::new(move |path, published| {
        let handle = handle.clone();
        let path = path.to_owned();
        let published = published.clone();
        let Ok(activity) = crate::activity::Activity::for_app(&handle) else {
            return;
        };
        tauri::async_runtime::spawn(async move {
            if let Err(error) = follow_published(&activity, &handle, path, published).await {
                eprintln!("following rewritten commits failed: {error}");
            }
        });
    });

    app.state::<CommitCache>().observe_publications(observer);
}

/// Follow against `published`, resolving `path` on disk rather than through the
/// open set: opening a repository publishes its first graph before registering
/// it, and that first graph is the one that sees a rewrite made while Trunk was
/// closed.
async fn follow_published<R: Runtime>(
    activity: &crate::activity::Activity,
    app: &AppHandle<R>,
    path: String,
    published: trunk_git::graph_input::GraphSnapshot,
) -> Result<(), String> {
    let raw = path.clone();
    let canonical = blocking_store(activity, move || {
        std::fs::canonicalize(&raw).map_err(|e| TrunkError::new("io", e.to_string()))
    })
    .await?;
    let store = open_store(activity, &app.state::<ReviewStoreState>(), app).await?;

    let target = canonical.clone();
    let handle = app.clone();
    let followed = blocking_store(activity, move || {
        let cache = handle.state::<CommitCache>();
        follow_rewritten_commits(&store, &target, &path, Some(&published), &cache)
    })
    .await?;
    if followed > 0 {
        emit_reviews_changed(app, &canonical);
    }

    Ok(())
}
