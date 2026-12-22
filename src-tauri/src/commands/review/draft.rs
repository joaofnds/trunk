use std::path::Path;

use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, drafts};

use super::repo_store::{blocking_store, prepare};
use crate::state::{RepoState, ReviewStoreState};

/// Write the per-repo draft row. Emits nothing: drafts are not panel-visible and
/// a per-keystroke emit would cause reload storms — today's deliberate silence,
/// kept.
///
/// # Errors
///
/// Returns whatever the store returns when the write fails.
pub fn save_draft_inner(
    store: &Store,
    canonical: &Path,
    text: &str,
    anchor: Option<&trunk_review::types::Anchor>,
    whole_file: bool,
    now: i64,
) -> Result<(), TrunkError> {
    // Quiet on purpose: a per-keystroke bump would make the poll refetch
    // every thread while the user types (plan §3).
    store.write_quiet(|tx| drafts::save(tx, canonical, text, anchor, whole_file, now))
}

/// The repo's draft, or `None` when it has none.
///
/// # Errors
///
/// Returns whatever the store returns when the read fails.
pub fn get_draft_inner(
    store: &Store,
    canonical: &Path,
) -> Result<Option<drafts::Draft>, TrunkError> {
    store.read(|conn| drafts::get(conn, canonical))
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
pub async fn save_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    text: String,
    anchor: Option<trunk_review::types::Anchor>,
    whole_file: bool,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        let now = trunk_review::reviewdb::now_secs();
        save_draft_inner(&store, &canonical, &text, anchor.as_ref(), whole_file, now)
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
pub async fn delete_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        store.write(|tx| drafts::delete(tx, &canonical))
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
pub async fn get_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Option<drafts::Draft>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || get_draft_inner(&store, &canonical)).await
}
