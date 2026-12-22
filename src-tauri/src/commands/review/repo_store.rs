use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, minted};

use crate::state::{OpenRepos, RepoState, ReviewStoreState};

/// Look the repo up in `RepoState`'s map and canonicalize its `PathBuf`.
/// Returns `not_open` when the path is not a currently-open repo.
fn canonical_of(path: &str, state_map: &OpenRepos) -> Result<PathBuf, TrunkError> {
    let path_buf = state_map.path_for(path)?;
    std::fs::canonicalize(path_buf).map_err(|e| TrunkError::new("io", e.to_string()))
}

/// The review store for this app, opening it on first use.
fn open_cached(
    slot: &Mutex<Option<Arc<Store>>>,
    data_dir: &Path,
) -> Result<Arc<Store>, TrunkError> {
    // The lock is held across the open on purpose: releasing it to open and
    // re-taking it to store would let two callers each open the store, and the
    // loser's handle would be dropped after it had already been handed out.
    let mut slot = slot.lock().unwrap();
    let store = match slot.as_ref() {
        Some(store) => Arc::clone(store),
        None => Arc::clone(slot.insert(Arc::new(trunk_review::reviewdb::open(data_dir)?))),
    };
    drop(slot);

    Ok(store)
}

/// Emit `reviews-changed` for `canonical`, logging on failure. The payload is
/// the canonical repo path, so the frontend's filter shape is unchanged. Failure
/// here is an unrecoverable runtime fault (dead event bus); the diagnostic goes
/// to stderr because the codebase has no `log` dependency.
pub(super) fn emit_reviews_changed<R: Runtime>(app: &AppHandle<R>, canonical: &Path) {
    if let Err(e) = app.emit("reviews-changed", canonical.to_string_lossy().into_owned()) {
        eprintln!(
            "reviews-changed emit failed for {}: {}",
            canonical.display(),
            e
        );
    }
}

/// Run store work off the async runtime. A contended SQLite write waits up to
/// `busy_timeout`, which would otherwise pin a tokio worker for five seconds —
/// the same reason the git2 paths already use `spawn_blocking`.
pub(crate) async fn blocking_store<T: Send + 'static>(
    activity: &crate::activity::Activity,
    f: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    activity
        .spawn_blocking(f)
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// Run `f` on the blocking pool, then emit `reviews-changed` for `canonical`.
/// Every review command that mutates the store ends this way, so a command
/// cannot mutate and forget the emit.
pub(super) async fn write_and_notify<R: Runtime, T: Send + 'static>(
    activity: &crate::activity::Activity,
    app: &AppHandle<R>,
    canonical: &Path,
    f: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    let v = blocking_store(activity, f).await?;
    emit_reviews_changed(app, canonical);
    Ok(v)
}

/// Resolve `path` and open the store. Every command below starts this way.
pub(super) async fn prepare<R: Runtime>(
    activity: &crate::activity::Activity,
    path: &str,
    state: &RepoState,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
) -> Result<(PathBuf, Arc<Store>), String> {
    let state_map = state.snapshot();
    let raw = path.to_string();
    let canonical = blocking_store(activity, move || canonical_of(&raw, &state_map)).await?;

    Ok((canonical, open_store(activity, store, app).await?))
}

/// How the review store knows commit `oid` in the repository at `path`: as a
/// snapshot Trunk minted, as a commit named before mints were recorded, or not.
pub(crate) async fn provenance<R: Runtime>(
    activity: &crate::activity::Activity,
    path: &str,
    state: &RepoState,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
    oid: git2::Oid,
) -> Result<minted::Provenance, String> {
    let (canonical, store) = prepare(activity, path, state, store, app).await?;

    blocking_store(activity, move || {
        store.read(|conn| minted::provenance_of(conn, &canonical, &oid.to_string()))
    })
    .await
}

/// The review store, opened off the async runtime: opening does
/// `create_dir_all`, four pragmas and the migration ladder, and can wait on
/// another process's write lock, for the reason `blocking_store` documents.
pub(super) async fn open_store<R: Runtime>(
    activity: &crate::activity::Activity,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
) -> Result<Arc<Store>, String> {
    let slot = store.0.clone_handle();
    let app_dir = crate::commands::store_data_dir(app)?;

    blocking_store(activity, move || open_cached(&slot, &app_dir)).await
}

/// The canonical path the backend keys this repo's reviews by.
///
/// The `reviews-changed` payload is that string, so the frontend filters on it without
/// re-canonicalizing (it cannot call `std::fs::canonicalize`).
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn canonical_repo_path(
    _activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<String, String> {
    let state_map = state.snapshot();
    let canonical = canonical_of(&path, &state_map).map_err(|e| e.to_json())?;

    Ok(canonical.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
