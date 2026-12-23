use tauri::{AppHandle, Runtime};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::now_secs;
use trunk_review::reviewdb::threads::NewThread;
use trunk_review::submission;
use trunk_review::target::Target;

use crate::commands::review::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn add_commit_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    commit_oid: CommitId,
    text: String,
    delivery: Delivery,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    let new = NewThread {
        text,
        target: Target::Commit(commit_oid.to_string()),
        cached_excerpt: None,
        delivery,
    };

    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| submission::submit(store, repo, new, now_secs()).map(drop))
        .await
}
