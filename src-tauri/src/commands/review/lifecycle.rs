use std::path::Path;

use reviews::Review;
use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, reviews};

use super::repo_store::{blocking_store, prepare, write_and_notify};
use super::snapshot_pins::{report_sweep, sweep_unanchored_pins};
use crate::state::{RepoState, ReviewStoreState};

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn list_reviews<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Vec<Review>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        store.read(|conn| reviews::list(conn, &canonical))
    })
    .await
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn create_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    title: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<String, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let id = write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| {
            let id = reviews::create(tx, &target, title.as_deref(), now)?;
            reviews::set_active(tx, &target, &id)?;
            Ok(id)
        })
    })
    .await?;

    Ok(id)
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn get_active_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Option<String>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        store.read(|conn| reviews::active(conn, &canonical))
    })
    .await
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn set_active_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        set_active_review_inner(&store, &target, &review_id)
    })
    .await?;

    Ok(())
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
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn rename_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    title: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| reviews::rename(tx, &target, &review_id, &title, now))
    })
    .await?;

    Ok(())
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
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn archive_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| reviews::archive(tx, &target, &review_id, now))
    })
    .await?;

    Ok(())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn unarchive_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| reviews::unarchive(tx, &target, &review_id, now))
    })
    .await?;

    Ok(())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn send_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| reviews::send_batch(tx, &target, &review_id, now))
    })
    .await?;

    Ok(())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn delete_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let repo_path = path.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        store.write(|tx| reviews::delete(tx, &target, &review_id))?;
        // Deleting a review is when a batch of pins becomes garbage: the
        // threads that anchored them go with it. The deletion has already
        // committed, so a failure here is not this command's failure — the
        // review is gone either way, and reporting an error would tell the
        // user a delete that happened did not.
        let now = trunk_review::reviewdb::now_secs();
        report_sweep(
            sweep_unanchored_pins(&store, &target, &repo_path, now),
            &target,
        );
        Ok(())
    })
    .await?;

    Ok(())
}
