use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::contents::StoredContents;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::reviews;

use crate::commands::review::contents::ReviewContents;
use crate::commands::review::repo_reviews::RepoReviews;
use crate::repo_path::RepoPath;
use crate::state::CommitCache;

/// What the review `review_id` holds, whether it is the active one or not.
#[tauri::command]
pub(crate) async fn read_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    review_id: ReviewId,
    cache: State<'_, CommitCache>,
    app: AppHandle<R>,
) -> Result<ReviewContents, TrunkError> {
    let repo_reviews = RepoReviews::open(&activity, &app, &path).await?;
    let graph = cache.open_snapshot(&path)?;

    repo_reviews
        .run(move |store, repo| {
            let stored = store.read(|conn| {
                reviews::belongs_to(conn, repo, &review_id)?;
                StoredContents::read(conn, repo, review_id)
            })?;

            ReviewContents::of(stored, &graph, &git2::Repository::open(repo)?)
        })
        .await
}
