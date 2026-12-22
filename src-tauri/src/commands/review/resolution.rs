use std::path::Path;

use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::resolution::{CommentResolution, resolve_all};
use trunk_review::reviewdb::{Store, reviews, threads};

use super::repo_store::{blocking_store, prepare};
use crate::state::{RepoState, ReviewStoreState};

/// Resolve only commit anchors after a refs-only event; retain file-pin results.
/// # Errors
/// Returns a store, repository or blocking-task error as JSON.
#[tauri::command]
pub async fn resolve_thread_refs<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Vec<CommentResolution>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;
    blocking_store(&activity, move || {
        resolve_thread_refs_inner(&store, &canonical, &path, review_id.as_deref())
    })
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
        threads::list_for_review(conn, &id, trunk_review::types::Channel::Human)
    })?;
    let repo = git2::Repository::open(repo_path)?;
    let anchors = threads
        .into_iter()
        .filter(|thread| thread.content_pin.is_none())
        .collect();
    Ok(resolve_all(&as_comments(anchors), &repo))
}

/// A thread as the anchor resolver wants it. The resolver predates threads and
/// takes the comment shape; mapping here keeps it untouched.
fn as_comments(threads: Vec<threads::Thread>) -> Vec<trunk_review::types::Comment> {
    threads
        .into_iter()
        .map(|t| trunk_review::types::Comment {
            id: t.id,
            text: t.text,
            anchor: t.anchor,
            cached_excerpt: t.cached_excerpt,
            commit_oid: t.commit_oid,
            content_pin: t.content_pin,
            whole_file: t.whole_file,
        })
        .collect()
}

/// Eagerly resolve every thread's anchor against the live repo: one
/// `CommentResolution` per thread so the panel shows orphan badges at load
/// without a click. Read-only.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn resolve_threads<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Vec<CommentResolution>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        let threads = store.read(|conn| {
            let Some(review_id) =
                reviews::requested_or_active(conn, &canonical, review_id.as_deref())?
            else {
                return Ok(vec![]);
            };
            threads::list_for_review(conn, &review_id, trunk_review::types::Channel::Human)
        })?;

        let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;

        Ok(resolve_all(&as_comments(threads), &repo))
    })
    .await
}
