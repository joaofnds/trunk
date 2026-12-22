use std::cell::OnceCell;
use std::path::Path;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::blob_reader::{WorkingTreeFile, read_working_tree_file_without_links};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::minted::Provenance;
use trunk_review::reviewdb::stale::{self, SnapshotStanding};
use trunk_review::snapshot::{in_memory_workdir_tree_oid, tree_matches_index};

use super::repo_reviews::RepoReviews;
use super::rewrites::follow_rewritten_commits;
use crate::state::CommitCache;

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
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn refresh_thread_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    app: AppHandle<R>,
) -> Result<usize, String> {
    follow_then_recompute(&activity, &app, path, recompute_staleness, true).await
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
    app: &AppHandle<R>,
    path: String,
    recompute: fn(&Store, &Path, &str) -> Result<usize, TrunkError>,
    announce_changes: bool,
) -> Result<usize, String> {
    let repo_reviews = RepoReviews::open(activity, app, &path).await?;

    let handle = app.clone();
    let (followed, changed) = repo_reviews
        .run(move |store, repo| {
            let cache = handle.state::<CommitCache>();
            let published = cache.snapshot(&path);
            let followed = follow_rewritten_commits(store, repo, &path, published.as_ref(), &cache)
                .unwrap_or_else(|error| {
                    eprintln!("following rewritten commits failed: {}", error.message);
                    0
                });
            Ok((followed, recompute(store, repo, &path)))
        })
        .await?;
    let marked = matches!(changed, Ok(count) if count > 0);
    if followed > 0 || (announce_changes && marked) {
        repo_reviews.announce();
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
    app: AppHandle<R>,
) -> Result<usize, String> {
    follow_then_recompute(&activity, &app, path, recompute_ref_staleness, false).await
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
pub fn recompute_staleness(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
) -> Result<usize, TrunkError> {
    let repo = git2::Repository::open(repo_path)?;
    let now = RepoNow {
        repo: &repo,
        path: Path::new(repo_path),
        workdir_tree: OnceCell::new(),
    };

    stale::recompute(
        store,
        canonical,
        &|oid, provenance| now.standing_of(oid, provenance),
        &|file_path| now.text_of(file_path),
    )
}

/// The repository as it stands during one pass.
struct RepoNow<'a> {
    repo: &'a git2::Repository,
    path: &'a Path,
    workdir_tree: OnceCell<git2::Oid>,
}

impl RepoNow<'_> {
    fn standing_of(
        &self,
        oid: &str,
        provenance: Provenance,
    ) -> Result<SnapshotStanding, TrunkError> {
        let Ok(oid) = git2::Oid::from_str(oid) else {
            return Ok(SnapshotStanding::NotASnapshot);
        };

        let commit = match self.repo.find_commit(oid) {
            Ok(commit) => commit,
            Err(absent) if absent.code() == git2::ErrorCode::NotFound => {
                return Ok(SnapshotStanding::Collected);
            }
            Err(unreadable) => return Err(unreadable.into()),
        };
        if !provenance.names_a_snapshot(&commit) {
            return Ok(SnapshotStanding::NotASnapshot);
        }

        let tree = commit.tree()?;
        if tree_matches_index(self.repo, &tree)? || tree.id() == self.workdir_tree()? {
            return Ok(SnapshotStanding::Current);
        }

        Ok(SnapshotStanding::Superseded)
    }

    /// The tree the working files would make, built once for the pass because it
    /// hashes them.
    fn workdir_tree(&self) -> Result<git2::Oid, TrunkError> {
        if let Some(tree) = self.workdir_tree.get() {
            return Ok(*tree);
        }

        let tree = in_memory_workdir_tree_oid(self.path)?;
        Ok(*self.workdir_tree.get_or_init(|| tree))
    }

    /// A working file's text, refusing a link at every component of its path, since
    /// that path is stored text. A file that is missing or not text reads as absent,
    /// which marks its pin stale.
    fn text_of(&self, file_path: &str) -> Option<String> {
        match read_working_tree_file_without_links(self.repo, file_path).ok()? {
            WorkingTreeFile::Binary { .. } => None,
            WorkingTreeFile::Text(bytes) => String::from_utf8(bytes).ok(),
        }
    }
}

/// Refresh the ref-dependent part of a thread's state without observing local files.
/// # Errors
/// Returns the store or repository observation error.
pub fn recompute_ref_staleness(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
) -> Result<usize, TrunkError> {
    let repo = git2::Repository::open(repo_path)?;

    stale::recompute_refs(store, canonical, &|oid, provenance| {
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
