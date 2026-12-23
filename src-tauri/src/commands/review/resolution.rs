use std::path::Path;

use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::resolution::{CommentResolution, resolve_all};
use trunk_review::reviewdb::{Store, reviews, threads};
use trunk_review::target::Target;

use super::repo_reviews::RepoReviews;

/// Resolve only commit anchors after a refs-only event; retain file-pin results.
/// # Errors
/// Returns a store, repository or blocking-task error.
#[tauri::command]
pub async fn resolve_thread_refs<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    app: AppHandle<R>,
) -> Result<Vec<CommentResolution>, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| resolve_thread_refs_inner(store, repo, &path, review_id.as_deref()))
        .await
}

/// Resolve anchors after remote refs change, retaining current-file projections.
/// # Errors
/// Returns the store or repository read error.
pub fn resolve_thread_refs_inner(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    review_id: Option<&str>,
) -> Result<Vec<CommentResolution>, TrunkError> {
    let threads = store.read(|conn| {
        let Some(id) = reviews::requested_or_active(conn, canonical, review_id)? else {
            return Ok(vec![]);
        };
        threads::list_for_review(conn, &id, trunk_review::channel::Channel::Human)
    })?;
    let repo = git2::Repository::open(repo_path)?;
    let anchored = threads
        .into_iter()
        .map(|thread| (thread.id, thread.target))
        .filter(|(_, target)| !matches!(target, Target::CurrentFile { .. }));

    Ok(resolve_all(anchored, &repo))
}

/// Eagerly resolve every thread's anchor against the live repo: one
/// `CommentResolution` per thread so the panel shows orphan badges at load
/// without a click. Read-only.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn resolve_threads<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    app: AppHandle<R>,
) -> Result<Vec<CommentResolution>, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| {
            let threads = store.read(|conn| {
                let Some(review_id) =
                    reviews::requested_or_active(conn, repo, review_id.as_deref())?
                else {
                    return Ok(vec![]);
                };
                threads::list_for_review(conn, &review_id, trunk_review::channel::Channel::Human)
            })?;

            let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;

            let targets = threads.into_iter().map(|thread| (thread.id, thread.target));

            Ok(resolve_all(targets, &repo))
        })
        .await
}
