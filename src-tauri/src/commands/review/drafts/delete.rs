use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::drafts;

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn delete_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| store.write(|tx| drafts::delete(tx, repo)))
        .await
}
