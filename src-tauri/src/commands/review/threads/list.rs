use std::path::Path;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};

use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::{Store, follows, history, reviews, threads};

use crate::commands::review::repo_reviews::RepoReviews;
use crate::commands::review::snapshots::sweep_once;
use crate::commands::review::threads::rendered::RenderedThread;
use crate::state::SweptRepos;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_threads<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<ReviewId>,
    swept: State<'_, SweptRepos>,
    app: AppHandle<R>,
) -> Result<Vec<RenderedThread>, TrunkError> {
    let swept_repos = swept.inner().clone_handle();

    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| {
            sweep_once(store, repo, &swept_repos);
            rendered_threads(store, repo, review_id.as_ref())
        })
        .await
}

/// The threads of the review `review_id` names, else of the repo's active one,
/// each with its replies.
///
/// A repo with no active review has no threads to show — an empty list, not an error:
/// there is no "session is active" concept left to report.
///
/// # Errors
///
/// Returns whatever the store returns when the read fails.
pub fn rendered_threads(
    store: &Store,
    canonical: &Path,
    review_id: Option<&ReviewId>,
) -> Result<Vec<RenderedThread>, TrunkError> {
    store.read(|conn| {
        let Some(review_id) = reviews::requested_or_active(conn, canonical, review_id)? else {
            return Ok(vec![]);
        };
        let listed = threads::list_with_replies(conn, &review_id, Channel::Human)?;
        let ids: Vec<ThreadId> = listed.iter().map(|(t, _)| t.id.clone()).collect();
        let mut histories = history::list_for_threads(conn, &ids)?;
        let mut follows = follows::list_for_threads(conn, &ids)?;
        let batch_held = reviews::holds_batch(conn, &review_id)?;

        Ok(listed
            .into_iter()
            .map(|(t, replies)| {
                let history = histories.remove(&t.id).unwrap_or_default();
                let followed = follows.remove(&t.id).unwrap_or_default();
                RenderedThread::from_thread(t, replies, history, followed, batch_held)
            })
            .collect())
    })
}
