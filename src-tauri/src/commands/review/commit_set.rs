use tauri::{AppHandle, Runtime, State};
use trunk_git::commit::summary;
use trunk_git::error::TrunkError;
use trunk_review::range::{compute_range_oids, review_commits, validate_range};
use trunk_review::reviewdb::{commits, minted, reviews, snapshots};
use trunk_review::types::SessionCommit;

use super::repo_store::{blocking_store, prepare, write_and_notify};
use crate::state::{CommitCache, RepoState, ReviewStoreState};

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn seed_review_range<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    base_oid: String,
    tip_oid: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
        let base = git2::Oid::from_str(&base_oid).map_err(TrunkError::from)?;
        let tip = git2::Oid::from_str(&tip_oid).map_err(TrunkError::from)?;
        validate_range(&repo, base, tip)?;
        let range_oids = compute_range_oids(&repo, base, tip)?;

        // One transaction: creating the review and seeding it are one gesture, and
        // a failure between them would strand an empty active review the user can
        // neither send nor explain.
        let now = trunk_review::reviewdb::now_secs();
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
            let review_id = reviews::ensure_active(tx, &target, now)?;
            commits::seed(tx, &review_id, &members)
        })
    })
    .await?;

    Ok(())
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn add_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| {
            let review_id = reviews::ensure_active(tx, &target, now)?;
            let subject = member_subject(&repo, &snapshots::get(tx, &target)?, &oid);
            commits::add(tx, &review_id, &oid, &subject)
        })
    })
    .await?;

    Ok(())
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
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn remove_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        store.write(|tx| {
            let Some(review_id) = reviews::active(tx, &target)? else {
                return Ok(());
            };
            commits::remove(tx, &review_id, &oid)
        })
    })
    .await?;

    Ok(())
}

/// The commits of the review `review_id` names, else of the active one, in graph
/// order. Read-only, no emit.
///
/// Dual path-keying: the commit set is read by CANONICAL key from the store; the
/// graph order comes from `CommitCache` by RAW path.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn list_session_commits<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    cache: State<'_, CommitCache>,
    app: AppHandle<R>,
) -> Result<Vec<SessionCommit>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let graph = cache
        .snapshot(&path)
        .ok_or_else(|| TrunkError::new("not_open", "Repository not open").to_json())?;

    blocking_store(&activity, move || {
        let (picked, threaded, snapshot_oids) = store.read(|conn| {
            let (picked, threaded) =
                match reviews::requested_or_active(conn, &canonical, review_id.as_deref())? {
                    Some(id) => (
                        commits::list(conn, &id)?
                            .into_iter()
                            .map(|c| c.oid)
                            .collect(),
                        commits::threaded(conn, &id)?,
                    ),
                    None => (vec![], vec![]),
                };
            // The repo holds only its current pair of snapshots, but a thread
            // keeps an older one alive, and the mint record still names it.
            let mut snapshot_oids = snapshots::get(conn, &canonical)?.oids();
            for oid in &threaded {
                if minted::was_minted(conn, &canonical, oid)? {
                    snapshot_oids.push(oid.clone());
                }
            }
            Ok((picked, threaded, snapshot_oids))
        })?;

        let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
        Ok(review_commits(
            &picked,
            &threaded,
            &snapshot_oids,
            &graph.select(
                picked
                    .iter()
                    .chain(&threaded)
                    .filter_map(|oid| git2::Oid::from_str(oid).ok()),
            ),
            &repo,
        ))
    })
    .await
}
