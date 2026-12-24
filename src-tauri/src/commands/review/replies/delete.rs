use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ReplyId;
use trunk_review::reviewdb::replies;

use crate::commands::review::repo_reviews::RepoReviews;

#[tauri::command]
pub(crate) async fn delete_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: ReplyId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| store.write(|tx| replies::delete(tx, repo, &id)))
        .await
}
