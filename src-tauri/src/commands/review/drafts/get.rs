use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::drafts::{self, Draft};

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

#[tauri::command]
pub(crate) async fn get_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    app: AppHandle<R>,
) -> Result<Option<Draft>, TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(|store, repo| store.read(|connection| drafts::get(connection, repo)))
        .await
}
