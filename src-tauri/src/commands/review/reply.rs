use std::path::Path;

use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, replies};

use super::repo_store::{blocking_store, emit_reviews_changed, prepare, write_and_notify};
use crate::state::{RepoState, ReviewStoreState};

/// Add a human-attributed reply to a thread. A UI write always records
/// `Channel::Human` — the CLI is the only writer that may ever record
/// `Channel::Agent` (spec §2).
///
/// # Errors
///
/// Returns `not_found` when `thread_id` names no thread in this repo, and
/// whatever the store returns when the write fails.
pub fn add_reply_inner(
    store: &Store,
    repo_path: &Path,
    thread_id: &str,
    text: &str,
    delivery: trunk_review::types::Delivery,
    now: i64,
) -> Result<String, TrunkError> {
    store.write(|tx| {
        replies::add(
            tx,
            repo_path,
            thread_id,
            text,
            trunk_review::types::Channel::Human,
            delivery,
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
pub async fn add_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    thread_id: String,
    text: String,
    delivery: trunk_review::types::Delivery,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        add_reply_inner(&store, &target, &thread_id, &text, delivery, now)
    })
    .await?;

    Ok(())
}

/// Edit a reply's text.
///
/// No `_inner` seam here, unlike `add_reply_inner`/`set_thread_state_inner`:
/// those hardcode `Channel::Human` (a command-layer rule worth testing on its
/// own), while this command adds no logic beyond the write — `replies::edit`
/// already does the full refusal check and is exercised directly in
/// `test_reviewdb.rs`.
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
pub async fn edit_reply<R: Runtime>(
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
        store.write(|tx| replies::edit(tx, &target, &id, &text, now))
    })
    .await?;

    Ok(())
}

/// No `_inner` seam here either, for the same reason as `edit_reply`:
/// `replies::delete` carries the whole refusal check and is tested directly.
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
pub async fn delete_reply<R: Runtime>(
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
        store.write(|tx| replies::delete(tx, &target, &id))
    })
    .await?;

    Ok(())
}

/// Record that the review panel showed the user these agent replies.
///
/// It announces the change only when one of them was unseen, so a panel
/// reporting the same replies again does not refresh every view of the
/// repository.
///
/// # Errors
///
/// Returns the store error as JSON, or `spawn_error` when the blocking task
/// cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn mark_replies_seen<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    ids: Vec<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<usize, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let changed = blocking_store(&activity, move || {
        store.write_if(
            |tx| replies::mark_seen(tx, &target, &ids),
            |changed| *changed > 0,
        )
    })
    .await?;
    if changed > 0 {
        emit_reviews_changed(&app, &canonical);
    }

    Ok(changed)
}
