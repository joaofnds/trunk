use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_input::GraphSnapshot;

use super::CommitCache;
use crate::repo_path::RepoPath;

impl CommitCache {
    /// The cached graph for `path`, or `None` when nothing has been built yet.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    #[must_use]
    pub fn snapshot(&self, path: &RepoPath) -> Option<GraphSnapshot> {
        self.graphs.lock().unwrap().get(path).cloned()
    }

    /// The graph of the repository open as `path`.
    pub(crate) fn open_snapshot(&self, path: &RepoPath) -> Result<GraphSnapshot, TrunkError> {
        self.snapshot(path)
            .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository not open"))
    }

    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    #[must_use]
    pub fn session_id(&self, path: &RepoPath) -> Option<u64> {
        self.graphs.lock().unwrap().session(path)
    }

    /// A publication still checked against the latest local watcher epoch.
    pub(crate) fn checked_revision(&self, path: &RepoPath) -> Option<u64> {
        self.graphs
            .lock()
            .unwrap()
            .published(path)
            .filter(|published| published.checked)
            .map(|published| published.revision)
    }

    /// Read one consistent graph revision, rejecting stale page/stat requests.
    pub(crate) fn read_versioned<T>(
        &self,
        path: &RepoPath,
        expected: Option<u64>,
        render: impl FnOnce(&GraphSnapshot, GraphVersion) -> T,
    ) -> Result<T, TrunkError> {
        self.read_versioned_with_session(path, expected, render)
            .map(|read| read.value)
    }

    /// Read a graph revision and its opening session atomically.
    pub(crate) fn read_versioned_with_session<T>(
        &self,
        path: &RepoPath,
        expected: Option<u64>,
        render: impl FnOnce(&GraphSnapshot, GraphVersion) -> T,
    ) -> Result<CachedGraphRead<T>, TrunkError> {
        let cache = self.graphs.lock().unwrap();
        let (session, published) = cache
            .session(path)
            .zip(cache.published(path))
            .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository not open"))?;
        let version = GraphVersion {
            revision: published.revision,
            checked: published.checked,
        };
        if expected.is_some_and(|expected| expected != version.revision) {
            return Err(TrunkError::new(
                Code::GraphChanged,
                "The graph revision changed",
            ));
        }
        let value = render(&published.graph, version);
        drop(cache);

        Ok(CachedGraphRead { value, session })
    }

    /// Reject a response whose graph revision changed while its data was computed.
    pub(crate) fn require_revision(
        &self,
        path: &RepoPath,
        revision: u64,
    ) -> Result<(), TrunkError> {
        self.read_versioned(path, Some(revision), |_, _| ())
    }
}

/// Which publication a graph read saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GraphVersion {
    pub revision: u64,
    /// Whether the cache vouches that the graph shows the repository as it
    /// stands. A local change the watcher reported, or a capture that raced a
    /// ref move, leaves it false until the next rebuild publishes.
    pub checked: bool,
}

pub(crate) struct CachedGraphRead<T> {
    pub value: T,
    pub session: u64,
}
