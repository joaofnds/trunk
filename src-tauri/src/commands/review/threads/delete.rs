use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::threads;

use crate::commands::review::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: ThreadId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| store.write(|tx| threads::delete(tx, repo, &id)))
        .await
}
