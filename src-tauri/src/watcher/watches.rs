use std::collections::HashMap;
#[cfg(feature = "test-util")]
use std::path::Path;
use std::sync::Mutex;

#[cfg(feature = "test-util")]
use tauri::{AppHandle, Runtime};
#[cfg(feature = "test-util")]
use trunk_git::error::{Code, TrunkError};
#[cfg(feature = "test-util")]
use trunk_watch::batch::Filter;
#[cfg(feature = "test-util")]
use trunk_watch::changes::{Changes, Paths};
#[cfg(feature = "test-util")]
use trunk_watch::git_dirs::GitDirs;
use trunk_watch::watch::Requests;

use super::ref_reconciliation::RefReconciliations;
#[cfg(feature = "test-util")]
use super::routing::ChangeRouter;
use super::watch_refresh::WatchRefresh;

/// A live watch, which stops once this drops.
struct LiveWatch(Requests);

impl Drop for LiveWatch {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// The repositories being watched, and the watch starts not yet finished.
#[derive(Default)]
pub struct Watches {
    live: HashMap<String, LiveWatch>,
    starting: HashMap<String, u64>,
    started: u64,
}

impl Watches {
    /// The repositories with a live watch, sorted.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn live_repositories(&self) -> Vec<String> {
        let mut repositories: Vec<String> = self.live.keys().cloned().collect();
        repositories.sort_unstable();

        repositories
    }

    pub(super) fn begin(&mut self, repo: String) -> u64 {
        self.started += 1;
        self.starting.insert(repo, self.started);

        self.started
    }

    /// Whether `start` is still the start of `repo` that a watch may finish, which
    /// it stops being once the repository is closed or opened again.
    pub(super) fn finish(&mut self, repo: &str, start: u64) -> bool {
        let current = self.starting.get(repo) == Some(&start);

        if current {
            self.starting.remove(repo);
        }

        current
    }

    /// Keeps the watch of `repo` that takes `requests` going until it is stopped or
    /// another takes its place.
    pub(super) fn record(&mut self, repo: String, requests: Requests) {
        self.live.insert(repo, LiveWatch(requests));
    }

    pub(super) fn stop(&mut self, repo: &str) {
        self.starting.remove(repo);
        self.live.remove(repo);
    }
}

pub struct WatcherState {
    pub watches: Mutex<Watches>,
    pub enabled: bool,
    pub(super) reconciliations: RefReconciliations,
}

impl Default for WatcherState {
    fn default() -> Self {
        Self {
            watches: Mutex::default(),
            enabled: true,
            reconciliations: RefReconciliations::default(),
        }
    }
}

impl WatcherState {
    /// Cover queued changes before reading the refreshed graph. Borrow the write
    /// turn so the batch stays held until the watcher acknowledges the request.
    pub(crate) async fn cover_pending(
        &self,
        repo: &str,
        session: u64,
        cache: &crate::state::CommitCache,
        _turn: &trunk_git::write_gate::Turn,
    ) -> Option<WatchRefresh> {
        let watch = self.watches.lock().unwrap().live.get(repo)?.0.clone();
        if cache.session_id(repo) != Some(session) {
            return None;
        }

        Some(WatchRefresh::request(watch).await)
    }

    /// A state that refuses to watch. The application test harness manages one of
    /// these, so `open_repo` runs unchanged while no filesystem watch is created.
    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// Deliver observed changes and join their ref reconciliation without waiting on a watch.
    /// # Errors
    /// Returns the error when the repository at `path` cannot be read, and `spawn_error`
    /// when the reconciliation task fails to join.
    #[cfg(feature = "test-util")]
    pub async fn deliver_changes<R: Runtime>(
        &self,
        path: &Path,
        changed: Paths,
        app: &AppHandle<R>,
    ) -> Result<(), TrunkError> {
        let git = GitDirs::of(&git2::Repository::open(path)?)?;
        let router = ChangeRouter::new(path, &git, app.clone(), self.reconciliations.clone());
        let batch = Filter::of(path, git).batch_of(Changes::Paths(changed));

        if let Some(reconciling) = batch.and_then(|batch| router.route(batch)) {
            reconciling
                .await
                .map_err(|error| TrunkError::new(Code::SpawnError, error.to_string()))?;
        }

        Ok(())
    }
}
