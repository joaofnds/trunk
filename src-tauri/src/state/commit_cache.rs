use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;

use super::commit_stats::CommitStatsCache;
use super::graph_cache::{GraphCache, GraphTicket};
use super::ref_visibility::RefVisibilityState;
use crate::diff_stat::DiffStat;

mod reading;

pub use reading::GraphVersion;

// Caches the full commit graph per open repo path.
// Populated on open_repo, cleared on close_repo, sliced by get_commit_graph.
pub struct CommitCache {
    pub(super) graphs: Mutex<GraphCache>,
    gates: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    observer: Mutex<Option<PublicationObserver>>,
    #[cfg(feature = "test-util")]
    held_observation: Mutex<Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>>,
}

impl CommitCache {
    #[must_use]
    pub fn new(cache: GraphCache) -> Self {
        Self {
            graphs: Mutex::new(cache),
            gates: Mutex::default(),
            observer: Mutex::default(),
            #[cfg(feature = "test-util")]
            held_observation: Mutex::default(),
        }
    }

    /// Tell `observer` of every later publication that replaces a repository's
    /// captured history, which is the moment a rewritten commit leaves the graph
    /// whichever route rebuilt it. A relayout, a visibility change or a worktree
    /// observation over the same history is not one.
    ///
    /// # Panics
    ///
    /// Panics when the observer lock is poisoned.
    pub fn observe_publications(&self, observer: PublicationObserver) {
        *self.observer.lock().unwrap() = Some(observer);
    }

    pub(super) fn announce_publication(&self, path: &str, snapshot: &GraphSnapshot) {
        let observer = self.observer.lock().unwrap().clone();
        if let Some(observer) = observer {
            observer(path, snapshot);
        }
    }

    /// Hold the next worktree observation before publication, for deterministic race tests.
    ///
    /// # Panics
    ///
    /// Panics when the observation lock is poisoned.
    #[cfg(feature = "test-util")]
    pub fn hold_next_refresh_observation(
        &self,
        observed: std::sync::mpsc::Sender<()>,
        resume: std::sync::mpsc::Receiver<()>,
    ) {
        *self.held_observation.lock().unwrap() = Some((observed, resume));
    }

    #[cfg(feature = "test-util")]
    pub(super) fn finish_refresh_observation(&self) {
        let observation = self.held_observation.lock().unwrap().take();
        if let Some((observed, resume)) = observation {
            observed.send(()).unwrap();
            resume.recv().unwrap();
        }
    }

    /// Start a new opening session, fencing any earlier close/reopen completion.
    ///
    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    pub fn open_session(&self, path: &str) {
        self.graphs.lock().unwrap().open_session(path);
    }

    /// Serialize capture and visibility publication for one worktree.
    ///
    /// # Panics
    ///
    /// Panics when the gate lock is poisoned.
    pub(super) async fn lock_rebuild(&self, path: &str) -> tokio::sync::OwnedMutexGuard<()> {
        let gate = self
            .gates
            .lock()
            .unwrap()
            .entry(path.to_owned())
            .or_default()
            .clone();
        gate.lock_owned().await
    }

    /// Capture the opening session before queueing work, including a first graph read.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when the repository closed.
    ///
    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    pub(crate) fn capture_session(&self, path: &str) -> Result<u64, TrunkError> {
        self.graphs.lock().unwrap().capture_session(path)
    }

    /// Reserve publication after the prior capture finishes, within the session
    /// that queued this work. Waiting work cannot enter a reopened repository.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when the captured opening session closed.
    ///
    /// # Panics
    ///
    /// Panics when a cache or gate lock is poisoned.
    pub(crate) async fn begin_rebuild(
        &self,
        path: &str,
        session: u64,
    ) -> Result<(tokio::sync::OwnedMutexGuard<()>, GraphTicket), TrunkError> {
        let gate = self.lock_rebuild(path).await;
        let ticket = {
            let mut cache = self.graphs.lock().unwrap();
            cache.require_session(path, session)?;
            cache.begin(path)?
        };
        Ok((gate, ticket))
    }

    /// Mark a local watcher input change before notifying frontend readers.
    ///
    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    pub fn invalidate(&self, path: &str) {
        self.graphs.lock().unwrap().invalidate(path);
    }

    /// Reserve a publication directly for tests that exercise publication fencing.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when the session closed.
    ///
    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    #[cfg(feature = "test-util")]
    pub fn begin_write(&self, path: &str) -> Result<GraphTicket, TrunkError> {
        self.graphs.lock().unwrap().begin(path)
    }

    /// Keep immutable per-commit statistics across graph revisions, while fencing
    /// work completed after its repository's opening session closed.
    ///
    /// The cache lock remains held through insertion, in the same Cache→Stats
    /// order used by versioned readers, so close cannot race the session check.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when the captured opening session closed.
    ///
    /// # Panics
    ///
    /// Panics when a cache lock is poisoned.
    pub(crate) fn store_stats_in_session(
        &self,
        path: &str,
        session: u64,
        commit_stats: &CommitStatsCache,
        stats: impl IntoIterator<Item = (CommitId, DiffStat)>,
    ) -> Result<(), TrunkError> {
        let cache = self.graphs.lock().unwrap();
        cache.require_session(path, session)?;
        commit_stats
            .0
            .lock()
            .unwrap()
            .extend(path.to_owned(), stats);
        drop(cache);
        Ok(())
    }

    /// Drop the cached graph for `path`.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    #[cfg(test)]
    pub fn forget(&self, path: &str) {
        self.graphs.lock().unwrap().forget(path);
    }

    pub(crate) fn forget_with_visibility(&self, path: &str, visibility: &RefVisibilityState) {
        let mut visibility = visibility.0.lock().unwrap();
        self.graphs.lock().unwrap().forget(path);
        visibility.remove(path);
    }
}

/// Told of each publication that installs a different captured history for a
/// repository, with that repository's path and the published snapshot.
pub type PublicationObserver = Arc<dyn Fn(&str, &GraphSnapshot) + Send + Sync>;

#[cfg(test)]
mod tests;
