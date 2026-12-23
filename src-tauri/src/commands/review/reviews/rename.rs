use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::{now_secs, reviews};

use crate::commands::review::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn rename_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: ReviewId,
    title: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| reviews::rename(tx, repo, &review_id, &title, now_secs()))
        })
        .await
}
