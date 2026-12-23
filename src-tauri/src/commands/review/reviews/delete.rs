use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::reviews;

use crate::commands::review::repo_reviews::RepoReviews;
use crate::commands::review::snapshots::sweep;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn delete_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: ReviewId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let repo_reviews = RepoReviews::open(&activity, &app, &path).await?;

    repo_reviews
        .change(move |store, repo| {
            store.write(|tx| reviews::delete(tx, repo, &review_id))?;
            // The deleted threads were what kept their snapshots' pins.
            sweep(store, repo);

            Ok(())
        })
        .await
}
