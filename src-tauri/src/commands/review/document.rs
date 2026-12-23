use std::path::Path;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::Store;

use super::repo_reviews::RepoReviews;

/// Open `repo_path` for its two path facts and assemble the review doc from
/// store rows, holding only the threads `shown` names; see
/// `trunk_review::doc::render_review_doc` for the assembly itself.
///
/// # Errors
///
/// Returns the git error when `repo_path` will not open, `not_found` when
/// `review_id` names no review, and whatever the store returns when the read
/// fails.
pub fn generate_review_doc_inner(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    review_id: &str,
    shown: &[String],
    environment: &Environment,
) -> Result<String, TrunkError> {
    // The repository contributes two path facts and nothing else — content
    // (subjects, excerpts) is stored, which is what lets the CLI render the
    // same doc with the repo closed.
    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;

    trunk_review::doc::render_review_doc(
        store,
        canonical,
        review_id,
        trunk_review::channel::Channel::Human,
        &trunk_review::doc::Shown::Only(shown),
        repo.workdir(),
        repo.path(),
        environment,
    )
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn generate_review_doc<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    thread_ids: Vec<String>,
    app: AppHandle<R>,
) -> Result<String, TrunkError> {
    let environment = app.state::<Environment>().inner().clone();

    RepoReviews::open(&activity, &app, &path)
        .await?
        .run(move |store, repo| {
            generate_review_doc_inner(store, repo, &path, &review_id, &thread_ids, &environment)
        })
        .await
}
