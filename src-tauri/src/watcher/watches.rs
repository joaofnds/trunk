use std::collections::HashMap;
#[cfg(feature = "test-util")]
use std::path::Path;
use std::sync::Mutex;

#[cfg(feature = "test-util")]
use tauri::{AppHandle, Runtime};
#[cfg(feature = "test-util")]
use trunk_git::error::{Code, TrunkError};
#[cfg(feature = "test-util")]
use trunk_watch::changes::Changes;

use super::ref_reconciliation::RefReconciliations;
use super::repo_watcher::RepoWatcher;
#[cfg(feature = "test-util")]
use super::routing::{ChangeRouter, Routed};
#[cfg(feature = "test-util")]
use super::start::open_for_watching;
use super::watch_refresh::WatchRefresh;

/// The repositories being watched, and the watch starts not yet finished.
#[derive(Default)]
pub struct Watches {
    pub(super) live: HashMap<String, RepoWatcher>,
    starting: HashMap<String, u64>,
    started: u64,
}

impl Watches {
    /// How many repositories have a live watch.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn live_count(&self) -> usize {
        self.live.len()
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
        let outbox = self.watches.lock().unwrap().live.get(repo)?.outbox.clone();
        if cache.session_id(repo) != Some(session) {
            return None;
        }
        WatchRefresh::request(outbox).await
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

    /// Deliver an observed batch and join its ref reconciliation without waiting on the pacer.
    /// # Errors
    /// Returns `spawn_error` if the reconciliation task fails to join.
    #[cfg(feature = "test-util")]
    pub async fn deliver_changes<R: Runtime>(
        &self,
        path: &Path,
        changed: trunk_watch::changes::Paths,
        app: &AppHandle<R>,
    ) -> Result<(), TrunkError> {
        let git = open_for_watching(path).map(|(git, _)| git);
        let routed = ChangeRouter::new(path, git, app.clone(), self.reconciliations.clone())
            .route(Changes::Paths(changed));

        if let Routed::Published(Some(task)) = routed {
            task.await
                .map_err(|error| TrunkError::new(Code::SpawnError, error.to_string()))?;
        }

        Ok(())
    }
}
