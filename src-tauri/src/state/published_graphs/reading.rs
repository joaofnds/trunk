use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_input::GraphSnapshot;

use super::PublishedGraphs;
use crate::repo_path::RepoPath;
use crate::state::graph_revision::GraphRevision;
use crate::state::repo_session::RepoSession;
use crate::state::session_id::SessionId;

impl PublishedGraphs {
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    #[must_use]
    pub fn snapshot(&self, path: &RepoPath) -> Option<GraphSnapshot> {
        self.graphs.lock().unwrap().get(path).cloned()
    }

    pub(crate) fn open_snapshot(&self, path: &RepoPath) -> Result<GraphSnapshot, TrunkError> {
        self.snapshot(path)
            .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository not open"))
    }

    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    #[must_use]
    pub fn session_id(&self, path: &RepoPath) -> Option<SessionId> {
        self.graphs.lock().unwrap().session(path)
    }

    pub(crate) fn session<'a>(&self, path: &'a RepoPath) -> Option<RepoSession<'a>> {
        let id = self.session_id(path)?;

        Some(RepoSession { path, id })
    }

    pub(crate) fn is_open(&self, session: RepoSession<'_>) -> bool {
        self.session_id(session.path) == Some(session.id)
    }

    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    #[must_use]
    pub fn checked_revision(&self, path: &RepoPath) -> Option<GraphRevision> {
        self.graphs
            .lock()
            .unwrap()
            .published(path)
            .filter(|published| published.checked)
            .map(|published| published.revision)
    }

    pub(crate) fn versioned(&self, path: &RepoPath) -> Result<VersionedGraph, TrunkError> {
        let cache = self.graphs.lock().unwrap();
        let shown = cache
            .session(path)
            .zip(cache.published(path))
            .map(|(session, published)| VersionedGraph {
                graph: published.graph.clone(),
                revision: published.revision,
                checked: published.checked,
                session,
            });
        drop(cache);

        shown.ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository not open"))
    }

    pub(crate) fn at_revision(
        &self,
        path: &RepoPath,
        revision: GraphRevision,
    ) -> Result<VersionedGraph, TrunkError> {
        let shown = self.versioned(path)?;
        if shown.revision != revision {
            return Err(TrunkError::new(
                Code::GraphChanged,
                "The graph revision changed",
            ));
        }

        Ok(shown)
    }

    pub(crate) fn versioned_in_session(
        &self,
        session: RepoSession<'_>,
    ) -> Result<VersionedGraph, TrunkError> {
        let shown = self.versioned(session.path)?;
        if shown.session != session.id {
            return Err(TrunkError::new(Code::NotOpen, "Repository session closed"));
        }

        Ok(shown)
    }
}

/// A published graph apart from the cache, whose one lock every repository's graph is
/// behind, so building thousands of rows from it holds up no other tab.
#[derive(Debug)]
pub(crate) struct VersionedGraph {
    pub graph: GraphSnapshot,
    pub revision: GraphRevision,
    /// Whether the cache vouches that the graph shows the repository as it
    /// stands. A local change the watcher reported, or a capture that raced a
    /// ref move, leaves it false until the next rebuild publishes.
    pub checked: bool,
    pub session: SessionId,
}
