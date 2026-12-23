use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::resolution::{self, CommentResolution};
use trunk_review::reviewdb::ids::ReviewId;

use crate::commands::review::repo_reviews::RepoReviews;

/// As [`resolve_threads`](super::resolve_threads), for the threads a change to the refs
/// alone can orphan. The view keeps what it knows of the others.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn resolve_thread_refs<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<ReviewId>,
    app: AppHandle<R>,
) -> Result<Vec<CommentResolution>, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| resolution::of_commit_threads(store, repo, review_id.as_ref()))
        .await
}
