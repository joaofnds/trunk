use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::anchor::Anchor;
use trunk_review::reviewdb::drafts::{self, Draft};
use trunk_review::reviewdb::now_secs;

use crate::commands::review::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn save_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    text: String,
    anchor: Option<Anchor>,
    whole_file: bool,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let draft = Draft {
        text,
        anchor,
        whole_file,
    };

    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| drafts::autosave(store, repo, &draft, now_secs()))
        .await
}
