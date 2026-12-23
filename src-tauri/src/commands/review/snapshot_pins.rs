use std::path::Path;

use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::snapshots::{self, RepoSnapshots};
use trunk_review::reviewdb::{Store, now_secs};
use trunk_review::snapshot::SnapshotKind;
use trunk_review::snapshot_pins;

use super::repo_reviews::RepoReviews;
use crate::state::SweptRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn ensure_review_snapshot<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    kind: SnapshotKind,
    app: AppHandle<R>,
) -> Result<String, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| snapshot_pins::ensure(store, repo, kind, now_secs()))
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn get_review_snapshots<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<RepoSnapshots, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(|store, repo| store.read(|conn| snapshots::get(conn, repo)))
        .await
}

/// Sweep the repository's snapshot pins the first time this process reads its reviews,
/// which is the closest to app start a store opened on first use has.
pub fn sweep_once(store: &Store, repo: &Path, swept: &SweptRepos) {
    if swept.claim(repo) {
        sweep(store, repo);
    }
}

/// Sweep the repository's snapshot pins, reporting a failure to stderr, since the command
/// the sweep rides on has done its own work by then.
pub(super) fn sweep(store: &Store, repo: &Path) {
    if let Err(error) = snapshot_pins::sweep(store, repo, now_secs()) {
        eprintln!(
            "snapshot pin sweep failed for {}: {}",
            repo.display(),
            error.message
        );
    }
}
