use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, minted};

use crate::activity::Activity;
use crate::commands::store_data_dir;
use crate::state::{OpenRepos, RepoState, ReviewStoreState};

/// One repository's reviews, as a command reaches them from the async runtime.
pub(super) struct RepoReviews<R: Runtime> {
    activity: Activity,
    app: AppHandle<R>,
    store: Arc<Store>,
    repo: PathBuf,
}

impl<R: Runtime> RepoReviews<R> {
    /// The reviews of the repository a window has open as `path`.
    pub(super) async fn open(
        activity: &Activity,
        app: &AppHandle<R>,
        path: &str,
    ) -> Result<Self, String> {
        let open_repos = app.state::<RepoState>().snapshot();
        let path = path.to_owned();
        let repo = blocking_store(activity, move || canonical_of(&path, &open_repos)).await?;

        Self::of_repo(activity, app, repo).await
    }

    /// The reviews of the repository at `repo`, a canonical path, open in a window or not.
    pub(super) async fn of_repo(
        activity: &Activity,
        app: &AppHandle<R>,
        repo: PathBuf,
    ) -> Result<Self, String> {
        let slot = app.state::<ReviewStoreState>().0.clone_handle();
        let data_dir = store_data_dir(app)?;
        let store = blocking_store(activity, move || open_cached(&slot, &data_dir)).await?;

        Ok(Self {
            activity: activity.clone(),
            app: app.clone(),
            store,
            repo,
        })
    }

    /// Runs `work` on the blocking pool with the store and the repository's canonical path.
    pub(super) async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store, &Path) -> Result<T, TrunkError> + Send + 'static,
    ) -> Result<T, String> {
        let store = Arc::clone(&self.store);
        let repo = self.repo.clone();
        blocking_store(&self.activity, move || work(&store, &repo)).await
    }

    /// Runs `work` as [`run`](Self::run) does, then tells every window that this
    /// repository's reviews changed.
    pub(super) async fn change<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store, &Path) -> Result<T, TrunkError> + Send + 'static,
    ) -> Result<T, String> {
        let answer = self.run(work).await?;
        self.announce();

        Ok(answer)
    }

    pub(super) fn announce(&self) {
        let repo = self.repo.to_string_lossy().into_owned();
        if let Err(error) = self.app.emit("reviews-changed", repo) {
            eprintln!(
                "reviews-changed emit failed for {}: {error}",
                self.repo.display()
            );
        }
    }
}

fn canonical_of(path: &str, open_repos: &OpenRepos) -> Result<PathBuf, TrunkError> {
    let path = open_repos.path_for(path)?;
    std::fs::canonicalize(path).map_err(|e| TrunkError::new("io", e.to_string()))
}

fn open_cached(
    slot: &Mutex<Option<Arc<Store>>>,
    data_dir: &Path,
) -> Result<Arc<Store>, TrunkError> {
    // The lock is held across the open on purpose: releasing it to open and
    // re-taking it to store would let two callers each open the store, and the
    // loser's handle would be dropped after it had already been handed out.
    let mut slot = slot.lock().unwrap();
    let store = match slot.as_ref() {
        Some(store) => Arc::clone(store),
        None => Arc::clone(slot.insert(Arc::new(trunk_review::reviewdb::open(data_dir)?))),
    };
    drop(slot);

    Ok(store)
}

/// Runs store work off the async runtime: a contended `SQLite` write waits up to
/// `busy_timeout`, which would otherwise pin a tokio worker for five seconds.
pub(crate) async fn blocking_store<T: Send + 'static>(
    activity: &Activity,
    work: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    activity
        .spawn_blocking(work)
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// How the review store knows commit `oid` in the repository at `path`: as a
/// snapshot Trunk minted, as a commit named before mints were recorded, or not.
pub(crate) async fn provenance<R: Runtime>(
    activity: &Activity,
    app: &AppHandle<R>,
    path: &str,
    oid: git2::Oid,
) -> Result<minted::Provenance, String> {
    RepoReviews::open(activity, app, path)
        .await?
        .run(move |store, repo| {
            store.read(|conn| minted::provenance_of(conn, repo, &oid.to_string()))
        })
        .await
}

/// The canonical path the backend keys this repository's reviews by.
///
/// `reviews-changed` carries that path, and the frontend, which cannot
/// canonicalize one itself, compares the two.
///
/// # Errors
///
/// Answers a failure as the JSON the frontend parses.
#[tauri::command]
pub async fn canonical_repo_path(
    _activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<String, String> {
    let canonical = canonical_of(&path, &state.snapshot()).map_err(|e| e.to_json())?;

    Ok(canonical.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
