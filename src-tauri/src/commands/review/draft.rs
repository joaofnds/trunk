use std::path::Path;

use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::drafts::Draft;
use trunk_review::reviewdb::{Store, drafts, now_secs};

use super::repo_reviews::RepoReviews;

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
    anchor: Option<&trunk_review::anchor::Anchor>,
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
pub fn get_draft_inner(store: &Store, canonical: &Path) -> Result<Option<Draft>, TrunkError> {
    store.read(|conn| drafts::get(conn, canonical))
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn save_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    text: String,
    anchor: Option<trunk_review::anchor::Anchor>,
    whole_file: bool,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| {
            save_draft_inner(store, repo, &text, anchor.as_ref(), whole_file, now_secs())
        })
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| store.write(|tx| drafts::delete(tx, repo)))
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<Option<Draft>, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(get_draft_inner)
        .await
}
