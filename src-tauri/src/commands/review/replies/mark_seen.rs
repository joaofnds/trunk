use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ReplyId;
use trunk_review::reviewdb::replies;

use crate::commands::review::repo_reviews::RepoReviews;

/// Record that the review panel showed the user these agent replies.
///
/// It announces the change only when one of them was unseen, so a panel
/// reporting the same replies again does not refresh every view of the
/// repository.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn mark_replies_seen<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    ids: Vec<ReplyId>,
    app: AppHandle<R>,
) -> Result<usize, TrunkError> {
    let repo_reviews = RepoReviews::open(&activity, &app, &path).await?;
    let changed = repo_reviews
        .run(move |store, repo| {
            store.write_if(
                |tx| replies::mark_seen(tx, repo, &ids),
                |changed| *changed > 0,
            )
        })
        .await?;
    if changed > 0 {
        repo_reviews.announce();
    }

    Ok(changed)
}
