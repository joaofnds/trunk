use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::snapshots::{self, RepoSnapshots};

use crate::commands::review::repo_reviews::RepoReviews;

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
