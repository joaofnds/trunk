use std::path::Path;

use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, threads};

use super::repo_store::{prepare, write_and_notify};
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
pub async fn edit_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    text: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| threads::edit(tx, &target, &id, &text, now))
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
pub async fn delete_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        store.write(|tx| threads::delete(tx, &target, &id))
    })
    .await?;

    Ok(())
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
    next: trunk_review::types::ThreadState,
    now: i64,
) -> Result<(), TrunkError> {
    store.write(|tx| {
        threads::set_state(
            tx,
            canonical,
            id,
            next,
            trunk_review::types::Channel::Human,
            now,
        )
    })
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
pub async fn set_thread_state<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    next: trunk_review::types::ThreadState,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        set_thread_state_inner(&store, &target, &id, next, now)
    })
    .await?;

    Ok(())
}
