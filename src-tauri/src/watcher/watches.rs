use std::collections::HashMap;
use std::sync::Mutex;

#[cfg(feature = "test-util")]
use std::path::PathBuf;

#[cfg(feature = "test-util")]
use tauri::{AppHandle, Runtime};
#[cfg(feature = "test-util")]
use trunk_git::error::{Code, TrunkError};
use trunk_watch::watch::Requests;
#[cfg(feature = "test-util")]
use trunk_watch::watch::Watch;

use super::ref_reconciliation::RefReconciliations;
#[cfg(feature = "test-util")]
use super::routing::ChangeRouter;
use super::watch_refresh::WatchRefresh;
use crate::repo_path::RepoPath;
use crate::state::{PublishedGraphs, RepoSession};

struct LiveWatch(Requests);

impl Drop for LiveWatch {
    fn drop(&mut self) {
        self.0.stop();
    }
}

#[derive(Default)]
pub struct Watches {
    live: HashMap<RepoPath, LiveWatch>,
    starting: HashMap<RepoPath, u64>,
    started: u64,
}

impl Watches {
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn live_repositories(&self) -> Vec<RepoPath> {
        let mut repositories: Vec<RepoPath> = self.live.keys().cloned().collect();
        repositories.sort_unstable();

        repositories
    }

    pub(super) fn begin(&mut self, repo: RepoPath) -> u64 {
        self.started += 1;
        self.starting.insert(repo, self.started);

        self.started
    }

    /// Whether `start` is still the start of `repo` that a watch may finish, which
    /// it stops being once the repository is closed or opened again.
    pub(super) fn finish(&mut self, repo: &RepoPath, start: u64) -> bool {
        let current = self.starting.get(repo) == Some(&start);

        if current {
            self.starting.remove(repo);
        }

        current
    }

    pub(super) fn record(&mut self, repo: RepoPath, requests: Requests) {
        self.live.insert(repo, LiveWatch(requests));
    }

    pub(super) fn stop(&mut self, repo: &RepoPath) {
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
        session: RepoSession<'_>,
        cache: &PublishedGraphs,
        _turn: &trunk_git::write_gate::Turn,
    ) -> Option<WatchRefresh> {
        let watch = self
            .watches
            .lock()
            .unwrap()
            .live
            .get(session.path)?
            .0
            .clone();
        if !cache.is_open(session) {
            return None;
        }

        Some(WatchRefresh::request(watch).await)
    }

    #[must_use]
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Default::default()
        }
    }

    /// # Errors
    /// Returns `git_error` when `repo` cannot be watched, and `spawn_error` when the
    /// reconciliation task fails to join.
    #[cfg(feature = "test-util")]
    pub async fn deliver_changes<R: Runtime>(
        &self,
        repo: &RepoPath,
        changed: impl IntoIterator<Item = PathBuf>,
        app: &AppHandle<R>,
    ) -> Result<(), TrunkError> {
        let reconciling = {
            let mut watch = Watch::of(repo.location(), |_, _| Ok(()))
                .map_err(|error| TrunkError::new(Code::GitError, error.to_string()))?;
            let router = ChangeRouter::new(
                repo.clone(),
                watch.git_dirs(),
                app.clone(),
                self.reconciliations.clone(),
            );

            watch
                .batch_of(changed)
                .and_then(|batch| router.route(batch))
        };

        if let Some(reconciling) = reconciling {
            reconciling
                .await
                .map_err(|error| TrunkError::new(Code::SpawnError, error.to_string()))?;
        }

        Ok(())
    }
}
