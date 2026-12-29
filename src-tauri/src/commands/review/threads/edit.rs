use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::{now_secs, threads};

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn edit_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    id: ThreadId,
    text: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|transaction| threads::edit(transaction, repo, &id, &text, now_secs()))
        })
        .await
}
