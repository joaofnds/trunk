use std::path::Path;

use tauri::{AppHandle, Manager, Runtime, State};
use trunk_git::blob_reader::WorkingTreeFile;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::Store;

use super::repo_store::{blocking_store, emit_reviews_changed, prepare};
use super::rewrites::follow_rewritten_commits;
use crate::state::{CommitCache, RepoState, ReviewStoreState};

/// Recompute this repo's thread staleness, announcing the result only when a
/// thread's value actually moved.
///
/// The frontend calls this once when it starts showing a repository, and from
/// its own `repo-changed` handler after that. Nothing on the
/// Rust side consumes that event, and the two existing seams are both wrong for
/// it: `list_threads` is never reached by a filesystem change, and `sweep_once`
/// runs at most once per process, so a recompute built to its shape would
/// freeze the flag at whatever it was when the app started.
///
/// A thread may name a commit that left the graph without the graph changing,
/// such as an unsent draft submitted on it, so the pass follows rewritten
/// commits first, against the graph published now.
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
pub async fn refresh_thread_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<usize, String> {
    follow_then_recompute(
        &activity,
        path,
        &state,
        &store,
        &app,
        recompute_staleness,
        true,
    )
    .await
}

/// Follow rewritten commits against the graph published now, then run
/// `recompute`, announcing a follow that moved anything, and the recompute's
/// changes when `announce_changes` asks for it.
///
/// A follow failure is not the recheck's failure, since the stale markers do
/// not depend on it, so it is reported to stderr and the recompute still runs.
/// A follow that committed is announced even when the recompute then fails.
async fn follow_then_recompute<R: Runtime>(
    activity: &crate::activity::Activity,
    path: String,
    state: &RepoState,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
    recompute: fn(&Store, &Path, &str) -> Result<usize, TrunkError>,
    announce_changes: bool,
) -> Result<usize, String> {
    let (canonical, store) = prepare(activity, &path, state, store, app).await?;

    let target = canonical.clone();
    let handle = app.clone();
    let (followed, changed) = blocking_store(activity, move || {
        let cache = handle.state::<CommitCache>();
        let published = cache.snapshot(&path);
        let followed = follow_rewritten_commits(&store, &target, &path, published.as_ref(), &cache)
            .unwrap_or_else(|error| {
                eprintln!("following rewritten commits failed: {}", error.message);
                0
            });
        Ok((followed, recompute(&store, &target, &path)))
    })
    .await?;
    let marked = matches!(changed, Ok(count) if count > 0);
    if followed > 0 || (announce_changes && marked) {
        emit_reviews_changed(app, &canonical);
    }

    changed.map_err(|error| error.to_json())
}

/// Refresh real commit availability after a refs-only event. The requesting view
/// reads the result directly, avoiding a broad review event and file resolution.
///
/// Rewritten commits are followed first, as in `refresh_thread_staleness`, and
/// a follow is announced, since it moves threads the view has not asked about.
///
/// # Errors
/// Returns a store, repository or blocking-task error as JSON.
#[tauri::command]
pub async fn refresh_thread_ref_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<usize, String> {
    follow_then_recompute(
        &activity,
        path,
        &state,
        &store,
        &app,
        recompute_ref_staleness,
        false,
    )
    .await
}

/// Recompute every thread's `stale` flag against the repo as it stands now,
/// returning how many rows changed.
///
/// Staleness is decided against the working tree and index as they are at this
/// instant, not against `repo_snapshots`. That pointer moves only when a comment
/// is submitted (`ensure_review_snapshot_inner` is its only writer, and
/// `DiffPanel` calls it on submit alone), so a recompute reading it would
/// compare a thread's snapshot against itself and never find one superseded —
/// which is the whole event this runs on.
///
/// A snapshot commit's tree is the tree it captured, so a thread is current
/// exactly when its commit's tree still equals one of the two trees the repo
/// would capture now. The real index is compared directly, without writing a
/// tree object. The worktree tree is built lazily in a memory-only object
/// database. Nothing on this path may write or freshen repository data.
///
/// An anchor oid the repository cannot resolve to a commit is stale whatever
/// kind of commit it was, because the code it describes is unreachable and the
/// thread's excerpt is the only surviving copy. Only an absence counts. A read
/// that fails any other way fails the pass and leaves every marker as it
/// stands, because a repack can fail a read of a live commit for one pass.
///
/// # Errors
///
/// Returns the git error when the repository will not open, an anchor object
/// is present and will not read, or its trees will not build, and whatever the
/// store returns when the write fails.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub fn recompute_staleness(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
) -> Result<usize, TrunkError> {
    use std::cell::RefCell;
    use trunk_review::reviewdb::minted::Provenance;
    use trunk_review::reviewdb::stale::SnapshotStanding;
    use trunk_review::snapshot::{in_memory_workdir_tree_oid, tree_matches_index};

    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;
    let current_workdir_tree = RefCell::new(None);

    let standing_of = |oid: &str, provenance: Provenance| {
        let Ok(parsed) = git2::Oid::from_str(oid) else {
            return Ok(SnapshotStanding::NotASnapshot);
        };

        let commit = match repo.find_commit(parsed) {
            Ok(commit) => commit,
            Err(absent) if absent.code() == git2::ErrorCode::NotFound => {
                return Ok(SnapshotStanding::Collected);
            }
            Err(unreadable) => return Err(unreadable.into()),
        };

        if !provenance.names_a_snapshot(&commit) {
            return Ok(SnapshotStanding::NotASnapshot);
        }

        let snapshot_tree = commit.tree()?;

        if tree_matches_index(&repo, &snapshot_tree)? {
            return Ok(SnapshotStanding::Current);
        }

        let cached_workdir_tree = *current_workdir_tree.borrow();
        let workdir_tree = if let Some(oid) = cached_workdir_tree {
            oid
        } else {
            let oid = in_memory_workdir_tree_oid(Path::new(repo_path))?;
            current_workdir_tree.replace(Some(oid));
            oid
        };

        Ok(if snapshot_tree.id() == workdir_tree {
            SnapshotStanding::Current
        } else {
            SnapshotStanding::Superseded
        })
    };

    // Refuse links at every path component. A thread's pinned path is stored
    // text, and an unavailable or non-text file simply reads as absent, which
    // marks the pin stale.
    let read_working_tree_file =
        |file_path: &str| match trunk_git::blob_reader::read_working_tree_file_without_links(
            &repo, file_path,
        )
        .ok()?
        {
            WorkingTreeFile::Binary { .. } => None,
            WorkingTreeFile::Text(bytes) => String::from_utf8(bytes).ok(),
        };

    trunk_review::reviewdb::stale::recompute(
        store,
        canonical,
        &standing_of,
        &read_working_tree_file,
    )
}

/// Refresh the ref-dependent part of a thread's state without observing local files.
/// # Errors
/// Returns the store or repository observation error.
pub fn recompute_ref_staleness(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
) -> Result<usize, TrunkError> {
    use trunk_review::reviewdb::minted::Provenance;
    let repo = git2::Repository::open(repo_path)?;

    trunk_review::reviewdb::stale::recompute_refs(store, canonical, &|oid, provenance| {
        let Ok(oid) = git2::Oid::from_str(oid) else {
            return Ok(Some(false));
        };

        match repo.find_commit(oid) {
            Ok(commit) => Ok((!provenance.names_a_snapshot(&commit)).then_some(false)),
            Err(error) if error.code() == git2::ErrorCode::NotFound => {
                Ok((provenance == Provenance::Unrecorded).then_some(true))
            }
            Err(error) => Err(error.into()),
        }
    })
}
