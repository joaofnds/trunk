use std::path::Path;

use reviews::Review;
use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, now_secs, reviews};

use super::repo_reviews::RepoReviews;
use super::snapshot_pins::{report_sweep, sweep_unanchored_pins};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_reviews<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<Vec<Review>, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| store.read(|conn| reviews::list(conn, repo)))
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn create_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    title: Option<String>,
    app: AppHandle<R>,
) -> Result<String, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| {
                let id = reviews::create(tx, repo, title.as_deref(), now_secs())?;
                reviews::set_active(tx, repo, &id)?;
                Ok(id)
            })
        })
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_active_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<Option<String>, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| store.read(|conn| reviews::active(conn, repo)))
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn set_active_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| set_active_review_inner(store, repo, &review_id))
        .await
}

/// Point the repo's new comments at `review_id`, the seam the app's Make
/// active goes through.
///
/// # Errors
///
/// Returns `not_found` when `review_id` belongs to another repo or to none,
/// `archived` when the review is archived, and whatever the store returns
/// when the write fails.
pub fn set_active_review_inner(
    store: &Store,
    canonical: &Path,
    review_id: &str,
) -> Result<(), TrunkError> {
    store.write(|tx| reviews::set_active_checked(tx, canonical, review_id))
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn rename_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    title: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| reviews::rename(tx, repo, &review_id, &title, now_secs()))
        })
        .await
}

/// Archiving puts a review away from the list and the agent, never deletes it.
///
/// Nothing is removed and the snapshot keepalive refs stay. Archiving the active
/// review clears the pointer, so the next comment opens a fresh review.
///
/// Pruning superseded refs is milestone 2's, deliberately paired with the renderer's
/// excerpt-source flip.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn archive_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| reviews::archive(tx, repo, &review_id, now_secs()))
        })
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn unarchive_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| reviews::unarchive(tx, repo, &review_id, now_secs()))
        })
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn send_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| reviews::send_batch(tx, repo, &review_id, now_secs()))
        })
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let repo_reviews = RepoReviews::open(&activity, &app, &path).await?;

    repo_reviews
        .change(move |store, repo| {
            store.write(|tx| reviews::delete(tx, repo, &review_id))?;
            // The deleted threads were what kept their snapshots' pins. The review is
            // gone by now, so a sweep that fails is reported and not answered.
            report_sweep(sweep_unanchored_pins(store, repo, &path, now_secs()), repo);

            Ok(())
        })
        .await
}
