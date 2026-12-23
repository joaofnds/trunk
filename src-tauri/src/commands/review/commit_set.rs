use tauri::{AppHandle, Runtime, State};
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_review::commit_set::{CommitSet, SessionCommit};
use trunk_review::range::CommitRange;
use trunk_review::reviewdb::{commits, now_secs, reviews, snapshots};
use trunk_review::snapshot::SnapshotKind;

use super::repo_reviews::RepoReviews;
use crate::state::CommitCache;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn seed_review_range<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    base_oid: CommitId,
    tip_oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, canonical| {
            let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
            let range = CommitRange {
                base: base_oid.oid(),
                tip: tip_oid.oid(),
            };
            let members = range
                .commits(&repo)?
                .into_iter()
                .map(|oid| {
                    Ok(commits::ReviewCommit {
                        oid: oid.to_string(),
                        subject: commit::summary(&repo.find_commit(oid)?),
                    })
                })
                .collect::<Result<Vec<_>, TrunkError>>()?;

            // One transaction: creating the review and seeding it are one gesture, and
            // a failure between them would strand an empty active review the user can
            // neither send nor explain.
            let now = now_secs();
            store.write(|tx| {
                let review_id = reviews::ensure_active(tx, canonical, now)?;
                commits::seed(tx, &review_id, &members)
            })
        })
        .await
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn add_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, canonical| {
            let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
            let now = now_secs();
            store.write(|tx| {
                let review_id = reviews::ensure_active(tx, canonical, now)?;
                let subject = member_subject(&repo, &snapshots::get(tx, canonical)?, oid)?;
                commits::add(tx, &review_id, &oid.to_string(), &subject)
            })
        })
        .await
}

/// The subject a commit joins the review under: a current snapshot's label, else the
/// commit's own summary, or none of either for a commit the repository no longer has.
///
/// Resolved when it is added, because the review document is written with no repository
/// open, and a snapshot git later collects keeps the label it was added under.
fn member_subject(
    repo: &git2::Repository,
    snapshots: &snapshots::RepoSnapshots,
    oid: CommitId,
) -> Result<String, TrunkError> {
    let written = oid.to_string();
    for kind in [SnapshotKind::Workdir, SnapshotKind::Index] {
        if snapshots.for_kind(kind) == Some(&written) {
            return Ok(kind.label().to_owned());
        }
    }

    let commit = commit::find(repo, oid.oid())?;

    Ok(commit.as_ref().map(commit::summary).unwrap_or_default())
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn remove_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: CommitId,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| {
                let Some(review_id) = reviews::active(tx, repo)? else {
                    return Ok(());
                };
                commits::remove(tx, &review_id, &oid.to_string())
            })
        })
        .await
}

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
    review_id: Option<String>,
    cache: State<'_, CommitCache>,
    app: AppHandle<R>,
) -> Result<Vec<SessionCommit>, TrunkError> {
    let repo_reviews = RepoReviews::open(&activity, &app, &path).await?;
    let graph = cache
        .snapshot(&path)
        .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository not open"))?;

    repo_reviews
        .run(move |store, repo| {
            let set = store.read(|conn| CommitSet::read(conn, repo, review_id.as_deref()))?;
            let graph = graph.select(set.oids().filter_map(|oid| git2::Oid::from_str(oid).ok()));

            set.in_graph_order(&graph, &git2::Repository::open(&path)?)
        })
        .await
}
