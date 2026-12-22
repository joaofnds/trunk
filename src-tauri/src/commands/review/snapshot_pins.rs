use std::path::Path;

use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, minted, pins, snapshots, threads};

use super::repo_store::{blocking_store, prepare, write_and_notify};
use crate::state::{RepoState, ReviewStoreState};

/// Reclaim this repo's abandoned snapshot pins, once per process.
///
/// The first review command to touch a repo is this process's "app start" for
/// it: the store opens lazily and per repo. Nothing panel-visible changes, so
/// this emits nothing. A sweep failure is not the caller's failure — the
/// command it rode in on has nothing to do with pins — so it is reported to
/// stderr and swallowed.
pub fn sweep_once(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    swept: &crate::state::SweptRepos,
) {
    if !swept.claim(canonical) {
        return;
    }

    let now = trunk_review::reviewdb::now_secs();
    report_sweep(
        sweep_unanchored_pins(store, canonical, repo_path, now),
        canonical,
    );
}

/// Reclaiming pins is housekeeping: it is never the purpose of the command it
/// rides on, and the caller's own work has already committed by the time it
/// runs. A failure goes to stderr so the command still reports what it did.
pub(super) fn report_sweep(result: Result<usize, TrunkError>, canonical: &Path) {
    if let Err(e) = result {
        eprintln!(
            "snapshot pin sweep failed for {}: {}",
            canonical.display(),
            e.message
        );
    }
}

/// Get-or-create the repo's snapshot for `kind` and return its OID.
///
/// The stored OID is `decide_snapshot`'s `prior`: on an unchanged tree it is
/// reused, so a submit does not mint a redundant snapshot commit. The snapshot
/// is pinned by a keepalive ref and this function never unpins anything. A
/// superseded pin outlives its snapshot until `sweep_unanchored_pins` reclaims
/// it: a submit resolves its snapshot and lands its thread in two separate
/// calls, so pruning on the supersession that falls between them would unpin
/// the commit an in-flight thread is about to anchor to.
///
/// # Errors
///
/// Returns the git error when the repository will not open or the snapshot
/// will not build, and whatever the store returns when the write fails.
pub fn ensure_review_snapshot_inner(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    kind: trunk_review::snapshot::SnapshotKind,
    now: i64,
) -> Result<String, TrunkError> {
    use trunk_review::snapshot::{decide_snapshot, keep_snapshot_ref};

    let prior = store.read(|conn| {
        Ok(snapshots::get(conn, canonical)?
            .for_kind(kind)
            .map(str::to_owned))
    })?;

    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;
    let prior_oid = match prior {
        Some(s) => Some(git2::Oid::from_str(&s).map_err(TrunkError::from)?),
        None => None,
    };
    // Pin and record under one lock, for the same reason the sweep does its own
    // git work inside its transaction: a ref pinned before its row is written
    // is a snapshot the sweep can see as garbage while a composer already holds
    // it. The two stores, git and SQLite, have to move together or the gap
    // between them is a window.
    let oid = store.write(|tx| {
        let (oid, _) = decide_snapshot(&repo, kind, prior_oid)?;
        keep_snapshot_ref(&repo, oid)?;

        let oid = oid.to_string();
        snapshots::set(tx, canonical, kind, &oid, now)?;
        pins::mark_minted(tx, canonical, &oid, now)?;
        // Here and never in `pins::mark_minted`, which `pins::reconcile` also
        // calls for any ref it finds in the keepalive namespace.
        minted::record(tx, canonical, &oid)?;

        Ok(oid)
    })?;

    Ok(oid)
}

/// Delete the keepalive refs of snapshots that are finished with.
///
/// A pin is reclaimable only when a thread once anchored to it and no thread
/// anchors to it now. "Nothing anchors to it right now" is not enough on its
/// own: a comment is submitted as two separate calls, so a snapshot minted for
/// a submit still in flight looks identical to an abandoned one. A
/// snapshot that has carried a thread can never be named again once its threads
/// are gone — unless it is handed out afresh, which re-protects it.
///
/// The record is reconciled against the refs first, so a pin minted before the
/// record existed is adopted rather than ignored, and a row for a ref that is
/// gone is dropped.
///
/// **Everything happens in one transaction, git included.** Deciding a pin is
/// garbage and then deleting its ref later is what this mechanism kept getting
/// wrong: six defects, four guards, each blind to some change in the window
/// between. There is no window here. A ref deletion costs ~0.1ms and the sweep
/// runs on the blocking pool, never the async runtime, so holding the store's
/// connection mutex across it is cheaper than the guards it replaces.
///
/// A ref that will not delete is skipped, not fatal: it keeps its row and the
/// next sweep tries again. The transaction still commits, because the rows it
/// drops describe refs that are actually gone.
///
/// # Errors
///
/// Returns the git error when the repository will not open or its pins will
/// not enumerate, and whatever the store returns when the write fails.
pub fn sweep_unanchored_pins(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    now: i64,
) -> Result<usize, TrunkError> {
    use trunk_review::snapshot::{pinned_snapshot_oids, prune_snapshot_ref};

    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;

    store.write_quiet(|tx| {
        let pinned = pinned_snapshot_oids(&repo)?;
        let on_disk: Vec<String> = pinned.iter().map(git2::Oid::to_string).collect();
        pins::reconcile(tx, canonical, &on_disk, now)?;

        let anchored = threads::anchored_oids(tx, canonical)?;
        let eligible = pins::reclaimable(tx, canonical, now)?;
        let current = snapshots::get(tx, canonical)?.oids();

        let mut reclaimed = 0;
        for oid in &pinned {
            let text = oid.to_string();
            if !eligible.contains(&text) || anchored.contains(&text) || current.contains(&text) {
                continue;
            }

            match prune_snapshot_ref(&repo, *oid) {
                Ok(()) => {
                    pins::forget(tx, canonical, std::slice::from_ref(&text))?;
                    reclaimed += 1;
                }
                Err(e) => eprintln!(
                    "pin {} in {} could not be unpinned: {}",
                    text,
                    canonical.display(),
                    e.message
                ),
            }
        }

        Ok(reclaimed)
    })
}

/// The repo's two current snapshot pins, one per kind.
///
/// # Errors
///
/// Returns whatever the store returns when the read fails.
pub fn read_snapshots_inner(
    store: &Store,
    canonical: &Path,
) -> Result<snapshots::RepoSnapshots, TrunkError> {
    store.read(|conn| snapshots::get(conn, canonical))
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
pub async fn ensure_review_snapshot<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    kind: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<String, String> {
    use trunk_review::snapshot::SnapshotKind;
    let snapshot_kind = match kind.as_str() {
        "workdir" => SnapshotKind::Workdir,
        "index" => SnapshotKind::Index,
        other => {
            return Err(
                TrunkError::new("bad_request", format!("unknown snapshot kind: {other}")).to_json(),
            );
        }
    };

    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let oid = write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        ensure_review_snapshot_inner(&store, &target, &path, snapshot_kind, now)
    })
    .await?;

    Ok(oid)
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
pub async fn get_review_snapshots<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<snapshots::RepoSnapshots, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || read_snapshots_inner(&store, &canonical)).await
}
