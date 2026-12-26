use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::deletion;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::now_secs;

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn delete_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    review_id: ReviewId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| deletion::delete_review(store, repo, &review_id, now_secs()))
        .await
}
