use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::anchor::Anchor;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::now_secs;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission;
use trunk_review::target::{Scope, Target};

use crate::commands::review::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn add_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    text: String,
    anchor: Anchor,
    cached_excerpt: String,
    delivery: Delivery,
    whole_file: bool,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let new = NewThread {
        text,
        target: Target::Diff {
            anchor,
            scope: Scope::of_flag(whole_file),
        },
        cached_excerpt: Some(cached_excerpt),
        delivery,
    };

    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| submission::submit(store, repo, new, now_secs()).map(drop))
        .await
}
