use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{now_secs, reviews};

use crate::commands::review::repo_reviews::RepoReviews;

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
