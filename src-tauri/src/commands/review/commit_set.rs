use std::path::Path;

use tauri::{AppHandle, Runtime, State};
use trunk_git::commit::summary;
use trunk_git::error::{Code, TrunkError};
use trunk_review::range::{compute_range_oids, review_commits, validate_range};
use trunk_review::reviewdb::{Store, commits, minted, now_secs, reviews, snapshots};
use trunk_review::types::SessionCommit;

use super::repo_reviews::RepoReviews;
use crate::state::CommitCache;

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn seed_review_range<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    base_oid: String,
    tip_oid: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, canonical| {
            let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
            let base = git2::Oid::from_str(&base_oid).map_err(TrunkError::from)?;
            let tip = git2::Oid::from_str(&tip_oid).map_err(TrunkError::from)?;
            validate_range(&repo, base, tip)?;
            let range_oids = compute_range_oids(&repo, base, tip)?;

            // One transaction: creating the review and seeding it are one gesture, and
            // a failure between them would strand an empty active review the user can
            // neither send nor explain.
            let now = now_secs();
            // A range walks real history, so subjects are plain summaries — no
            // snapshot can appear in it.
            let members: Vec<commits::ReviewCommit> = range_oids
                .iter()
                .map(|oid| commits::ReviewCommit {
                    oid: oid.clone(),
                    subject: commit_summary(&repo, oid),
                })
                .collect();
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
    oid: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, canonical| {
            let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
            let now = now_secs();
            store.write(|tx| {
                let review_id = reviews::ensure_active(tx, canonical, now)?;
                let subject = member_subject(&repo, &snapshots::get(tx, canonical)?, &oid);
                commits::add(tx, &review_id, &oid, &subject)
            })
        })
        .await
}

/// The subject a commit-set member is stored under: a current snapshot's
/// synthetic label, a real commit's summary, or '' when neither resolves.
/// Resolved once, at add time — the doc renders from the stored value with no
/// repository open, and a snapshot gc later collects keeps the label it
/// was added under (ruling 2026-08-31).
fn member_subject(repo: &git2::Repository, snaps: &snapshots::RepoSnapshots, oid: &str) -> String {
    use trunk_review::snapshot::SnapshotKind;

    for kind in [SnapshotKind::Workdir, SnapshotKind::Index] {
        if snaps.for_kind(kind) == Some(oid) {
            return kind.label().to_string();
        }
    }

    commit_summary(repo, oid)
}

fn commit_summary(repo: &git2::Repository, oid: &str) -> String {
    git2::Oid::from_str(oid)
        .ok()
        .and_then(|o| repo.find_commit(o).ok())
        .map(|commit| summary(&commit))
        .unwrap_or_default()
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn remove_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    app: AppHandle<R>,
) -> Result<(), TrunkError> {
    RepoReviews::open(&activity, &app, &path)
        .await?
        .change(move |store, repo| {
            store.write(|tx| {
                let Some(review_id) = reviews::active(tx, repo)? else {
                    return Ok(());
                };
                commits::remove(tx, &review_id, &oid)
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
            let set = CommitSet::of(store, repo, review_id.as_deref())?;
            let named = set.picked.iter().chain(&set.threaded);
            let graph = graph.select(named.filter_map(|oid| git2::Oid::from_str(oid).ok()));
            let repo = git2::Repository::open(&path)?;

            Ok(review_commits(
                &set.picked,
                &set.threaded,
                &set.snapshots,
                &graph,
                &repo,
            ))
        })
        .await
}

#[derive(Default)]
struct CommitSet {
    picked: Vec<String>,
    /// Commits a thread of the review is about, picked or not.
    threaded: Vec<String>,
    snapshots: Vec<String>,
}

impl CommitSet {
    fn of(store: &Store, repo: &Path, review_id: Option<&str>) -> Result<Self, TrunkError> {
        store.read(|conn| {
            let mut snapshots = snapshots::get(conn, repo)?.oids();
            let Some(review) = reviews::requested_or_active(conn, repo, review_id)? else {
                return Ok(Self {
                    snapshots,
                    ..Self::default()
                });
            };

            let picked = commits::list(conn, &review)?;
            let threaded = commits::threaded(conn, &review)?;
            // The repo holds only its current pair of snapshots, but a thread
            // keeps an older one alive, and the mint record still names it.
            for oid in &threaded {
                if minted::was_minted(conn, repo, oid)? {
                    snapshots.push(oid.clone());
                }
            }

            Ok(Self {
                picked: picked.into_iter().map(|commit| commit.oid).collect(),
                threaded,
                snapshots,
            })
        })
    }
}
