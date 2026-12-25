use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::resolution::{self, CommentResolution};
use trunk_review::reviewdb::ids::ReviewId;

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

/// Whether each thread of the review still resolves against the repository, so the panel
/// marks the orphans as it loads.
#[tauri::command]
pub(crate) async fn resolve_threads<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    review_id: Option<ReviewId>,
    app: AppHandle<R>,
) -> Result<Vec<CommentResolution>, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| resolution::of_review(store, repo, review_id.as_ref()))
        .await
}
