use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ReplyId;
use trunk_review::reviewdb::{now_secs, replies};

use crate::commands::review::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn edit_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: ReplyId,
    text: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| replies::edit(tx, repo, &id, &text, now_secs()))
        })
        .await
}
