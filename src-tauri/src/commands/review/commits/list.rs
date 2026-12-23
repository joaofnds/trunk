use tauri::{AppHandle, Runtime, State};
use trunk_git::error::{Code, TrunkError};
use trunk_review::commit_set::{CommitSet, SessionCommit};
use trunk_review::reviewdb::ids::ReviewId;

use crate::commands::review::repo_reviews::RepoReviews;
use crate::state::CommitCache;

/// The commits of the review `review_id` names, else of the active one, in graph
/// order. Read-only, no emit.
///
/// Dual path-keying: the commit set is read by CANONICAL key from the store; the
/// graph order comes from `CommitCache` by RAW path.
///
/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn list_session_commits<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<ReviewId>,
    cache: State<'_, CommitCache>,
    app: AppHandle<R>,
) -> Result<Vec<SessionCommit>, TrunkError> {
    let repo_reviews = RepoReviews::open(&activity, &app, &path).await?;
    let graph = cache
        .snapshot(&path)
        .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository not open"))?;

    repo_reviews
        .run(move |store, repo| {
            let set = store.read(|conn| CommitSet::read(conn, repo, review_id.as_ref()))?;
            let graph = graph.select(set.oids().filter_map(|oid| git2::Oid::from_str(oid).ok()));

            set.in_graph_order(&graph, &git2::Repository::open(&path)?)
        })
        .await
}
