use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::{now_secs, threads};
use trunk_review::thread_state::ThreadState;

use crate::commands::review::repo_reviews::RepoReviews;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn set_thread_state<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: ThreadId,
    next: ThreadState,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| threads::set_state(tx, repo, &id, next, Channel::Human, now_secs()))
        })
        .await
}
