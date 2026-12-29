mod reading;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use trunk_git::commit_id::CommitId;
use trunk_git::diff_stat::DiffStat;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;

use super::commit_stats::CommitStatsCache;
use super::graph_cache::{GraphCache, GraphTicket};
use super::ref_visibility::RefVisibilityState;
use super::repo_session::RepoSession;
use crate::repo_path::RepoPath;

pub(crate) use reading::VersionedGraph;

pub struct PublishedGraphs {
    pub(super) graphs: Mutex<GraphCache>,
    gates: Mutex<HashMap<RepoPath, Arc<tokio::sync::Mutex<()>>>>,
    observer: Mutex<Option<PublicationObserver>>,
    #[cfg(test)]
    held_observation: Mutex<Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>>,
}

impl PublishedGraphs {
    #[must_use]
    pub fn new(cache: GraphCache) -> Self {
        Self {
            graphs: Mutex::new(cache),
            gates: Mutex::default(),
            observer: Mutex::default(),
            #[cfg(test)]
            held_observation: Mutex::default(),
        }
    }

    /// Told only of a publication that replaces a repository's captured history. A
    /// relayout, a visibility change or a worktree observation over the same history is not
    /// one.
    pub(crate) fn observe_publications(&self, observer: PublicationObserver) {
        *self.observer.lock().unwrap() = Some(observer);
    }

    pub(super) fn announce_publication(&self, path: &RepoPath, snapshot: &GraphSnapshot) {
        let observer = self.observer.lock().unwrap().clone();
        if let Some(observer) = observer {
            observer(path, snapshot);
        }
    }

    #[cfg(test)]
    pub(crate) fn hold_next_refresh_observation(
        &self,
        observed: std::sync::mpsc::Sender<()>,
        resume: std::sync::mpsc::Receiver<()>,
    ) {
        *self.held_observation.lock().unwrap() = Some((observed, resume));
    }

    #[cfg(test)]
    pub(super) fn finish_refresh_observation(&self) {
        let observation = self.held_observation.lock().unwrap().take();
        if let Some((observed, resume)) = observation {
            observed.send(()).unwrap();
            resume.recv().unwrap();
        }
    }

    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    pub fn open_session(&self, path: &RepoPath) {
        self.graphs.lock().unwrap().open_session(path);
    }

    pub(super) async fn lock_rebuild(&self, path: &RepoPath) -> tokio::sync::OwnedMutexGuard<()> {
        let gate = self
            .gates
            .lock()
            .unwrap()
            .entry(path.to_owned())
            .or_default()
            .clone();
        gate.lock_owned().await
    }

    pub(crate) fn capture_session<'a>(
        &self,
        path: &'a RepoPath,
    ) -> Result<RepoSession<'a>, TrunkError> {
        let id = self.graphs.lock().unwrap().capture_session(path)?;

        Ok(RepoSession { path, id })
    }

    pub(crate) async fn begin_rebuild(
        &self,
        session: RepoSession<'_>,
    ) -> Result<(tokio::sync::OwnedMutexGuard<()>, GraphTicket), TrunkError> {
        let gate = self.lock_rebuild(session.path).await;
        let ticket = {
            let mut cache = self.graphs.lock().unwrap();
            cache.require_session(session.path, session.id)?;
            cache.begin(session.path)?
        };

        Ok((gate, ticket))
    }

    /// Mark a local watcher input change before notifying frontend readers.
    pub(crate) fn invalidate(&self, path: &RepoPath) {
        self.graphs.lock().unwrap().invalidate(path);
    }

    #[cfg(test)]
    pub(crate) fn begin_write(&self, path: &RepoPath) -> Result<GraphTicket, TrunkError> {
        self.graphs.lock().unwrap().begin(path)
    }

    /// The cache lock is held through the insertion, in the order the versioned readers
    /// take the two locks, so a close cannot race the session check.
    pub(crate) fn store_stats_in_session(
        &self,
        session: RepoSession<'_>,
        commit_stats: &CommitStatsCache,
        stats: impl IntoIterator<Item = (CommitId, DiffStat)>,
    ) -> Result<(), TrunkError> {
        let cache = self.graphs.lock().unwrap();
        cache.require_session(session.path, session.id)?;
        commit_stats
            .0
            .lock()
            .unwrap()
            .extend(session.path.clone(), stats);
        drop(cache);

        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn forget(&self, path: &RepoPath) {
        self.graphs.lock().unwrap().forget(path);
    }

    pub(crate) fn forget_with_visibility(&self, path: &RepoPath, visibility: &RefVisibilityState) {
        let mut visibility = visibility.0.lock().unwrap();
        self.graphs.lock().unwrap().forget(path);
        visibility.remove(path);
    }
}

pub(crate) type PublicationObserver = Arc<dyn Fn(&RepoPath, &GraphSnapshot) + Send + Sync>;

#[cfg(test)]
mod tests;
