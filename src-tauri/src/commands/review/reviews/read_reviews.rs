use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::contents::StoredContents;
use trunk_review::reviewdb::reviews::{self, Review};
use trunk_review::reviewdb::snapshots::{self, RepoSnapshots};
use ts_rs::TS;

use crate::commands::review::contents::ReviewContents;
use crate::commands::review::repo_reviews::RepoReviews;
use crate::commands::review::snapshots::sweep_once;
use crate::state::{CommitCache, SweptRepos};

/// Everything a window shows of a repository's reviews, as the store held it at one
/// moment, so no part is from before a change another part has.
#[derive(Debug, Serialize, Clone, TS)]
pub struct RepositoryReviews {
    pub reviews: Vec<Review>,
    /// What the review new comments land in holds, or null when there is none.
    pub active: Option<ReviewContents>,
    pub snapshots: RepoSnapshots,
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn read_reviews<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    swept: State<'_, SweptRepos>,
    cache: State<'_, CommitCache>,
    app: AppHandle<R>,
) -> Result<RepositoryReviews, TrunkError> {
    let repo_reviews = RepoReviews::open(&activity, &app, &path).await?;
    let graph = cache.open_snapshot(&path)?;
    let swept_repos = swept.inner().clone_handle();

    repo_reviews
        .run(move |store, repo| {
            sweep_once(store, repo, &swept_repos);
            let (reviews, active, snapshots) = store.read(|conn| {
                let active = reviews::active(conn, repo)?
                    .map(|id| StoredContents::read(conn, repo, id))
                    .transpose()?;

                Ok((
                    reviews::list(conn, repo)?,
                    active,
                    snapshots::get(conn, repo)?,
                ))
            })?;
            let git = git2::Repository::open(repo)?;

            Ok(RepositoryReviews {
                reviews,
                active: active
                    .map(|stored| ReviewContents::of(stored, &graph, &git))
                    .transpose()?,
                snapshots,
            })
        })
        .await
}
