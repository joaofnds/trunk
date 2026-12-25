use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::drafts::{self, Draft};
use trunk_review::reviewdb::now_secs;

use crate::commands::review::repo_reviews::RepoReviews;

#[tauri::command]
pub(crate) async fn save_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    draft: Draft,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| drafts::autosave(store, repo, &draft, now_secs()))
        .await
}
