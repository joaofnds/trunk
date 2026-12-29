use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ReplyId;
use trunk_review::reviewdb::{now_secs, replies};

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn edit_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    id: ReplyId,
    text: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|transaction| replies::edit(transaction, repo, &id, &text, now_secs()))
        })
        .await
}
