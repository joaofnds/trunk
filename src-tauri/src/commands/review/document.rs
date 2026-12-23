use tauri::{AppHandle, Manager, Runtime};
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;
use trunk_review::channel::Channel;
use trunk_review::doc::{CheckoutPaths, ReviewDoc, Shown, render_review_doc};
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};

use super::repo_reviews::RepoReviews;

/// The document holding the threads the panel shows, which are the ones `thread_ids` names.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn generate_review_doc<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: ReviewId,
    thread_ids: Vec<ThreadId>,
    app: AppHandle<R>,
) -> Result<String, TrunkError> {
    let environment = app.state::<Environment>().inner().clone();

    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| {
            let doc = ReviewDoc {
                review_id: &review_id,
                reader: Channel::Human,
                shown: Shown::Only(&thread_ids),
            };
            let opened = git2::Repository::open(&path)?;

            render_review_doc(store, repo, &doc, &CheckoutPaths::of(&opened), &environment)
        })
        .await
}
