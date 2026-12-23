use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::{now_secs, reviews};

use crate::commands::review::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn create_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    title: Option<String>,
    app: AppHandle<R>,
) -> Result<ReviewId, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| {
                let id = reviews::create(tx, repo, title.as_deref(), now_secs())?;
                reviews::set_active(tx, repo, &id)?;
                Ok(id)
            })
        })
        .await
}
