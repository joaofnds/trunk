use tauri::{AppHandle, Runtime};
use trunk_git::error::TrunkError;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::{now_secs, replies};

use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;

/// A reply sent from the window is the user's. Only the command line may record one as
/// the agent's.
#[tauri::command]
pub(crate) async fn add_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    thread_id: ThreadId,
    text: String,
    delivery: Delivery,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store
                .write(|transaction| {
                    replies::add(
                        transaction,
                        repo,
                        &thread_id,
                        &text,
                        Channel::Human,
                        delivery,
                        now_secs(),
                    )
                })
                .map(drop)
        })
        .await
}
