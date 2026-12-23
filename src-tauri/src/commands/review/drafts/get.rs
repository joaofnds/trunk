use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::drafts::{self, Draft};

use crate::commands::review::repo_reviews::RepoReviews;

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
        .run(|store, repo| store.read(|conn| drafts::get(conn, repo)))
        .await
}
