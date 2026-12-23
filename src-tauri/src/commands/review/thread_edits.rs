use std::path::Path;

use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, now_secs, threads};

use super::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn edit_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    text: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| threads::edit(tx, repo, &id, &text, now_secs()))
        })
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| store.write(|tx| threads::delete(tx, repo, &id)))
        .await
}

/// Move a thread's state from a UI gesture — always `Channel::Human`; the CLI
/// is the only caller that may claim `Channel::Agent` (spec §2).
///
/// # Errors
///
/// Returns `not_found` when `id` names no thread in this repo,
/// `illegal_transition` when a human may not make that move, and whatever the
/// store returns when the write fails.
pub fn set_thread_state_inner(
    store: &Store,
    canonical: &Path,
    id: &str,
    next: trunk_review::thread_state::ThreadState,
    now: i64,
) -> Result<(), TrunkError> {
    store.write(|tx| {
        threads::set_state(
            tx,
            canonical,
            id,
            next,
            trunk_review::channel::Channel::Human,
            now,
        )
    })
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn set_thread_state<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    next: trunk_review::thread_state::ThreadState,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| set_thread_state_inner(store, repo, &id, next, now_secs()))
        .await
}
