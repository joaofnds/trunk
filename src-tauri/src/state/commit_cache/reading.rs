use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_input::GraphSnapshot;

use super::CommitCache;

impl CommitCache {
    /// The cached graph for `path`, or `None` when nothing has been built yet.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    #[must_use]
    pub fn snapshot(&self, path: &str) -> Option<GraphSnapshot> {
        self.graphs.lock().unwrap().get(path).cloned()
    }

    /// The graph of the repository open as `path`.
    ///
    /// # Errors
    ///
    /// Returns `not_open` when `path` names no open repository.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    pub fn open_snapshot(&self, path: &str) -> Result<GraphSnapshot, TrunkError> {
        self.snapshot(path)
            .ok_or_else(|| TrunkError::new(Code::NotOpen, "Repository not open"))
    }

    /// The page of `path`'s cached graph `render` names, or `None` when nothing has been
    /// built for `path` yet. Takes a closure rather than returning the snapshot so a caller
    /// that only needs one page never clones the whole layout.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    pub fn read<T>(&self, path: &str, render: impl FnOnce(&GraphSnapshot) -> T) -> Option<T> {
        self.graphs.lock().unwrap().get(path).map(render)
    }

    /// Whether a graph has been cached for `path`.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    #[must_use]
    pub fn holds(&self, path: &str) -> bool {
        self.graphs.lock().unwrap().holds(path)
    }

    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    #[must_use]
    pub fn session_id(&self, path: &str) -> Option<u64> {
        self.graphs.lock().unwrap().session(path)
    }

    /// A publication still checked against the latest local watcher epoch.
    pub(crate) fn checked_revision(&self, path: &str) -> Option<u64> {
        self.graphs
            .lock()
            .unwrap()
            .published(path)
            .filter(|published| published.checked)
            .map(|published| published.revision)
    }

    /// Read one consistent graph revision, rejecting stale page/stat requests.
    ///
    /// # Errors
    ///
    /// Returns `not_open` for an absent graph and `graph_changed` for a stale revision.
    ///
    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    pub(crate) fn read_versioned<T>(
        &self,
        path: &str,
        expected: Option<u64>,
        render: impl FnOnce(&GraphSnapshot, GraphVersion) -> T,
    ) -> Result<T, TrunkError> {
        self.read_versioned_with_session(path, expected, render)
            .map(|read| read.value)
    }

    /// Read a graph revision and its opening session atomically.
    ///
    /// # Errors
    ///
    /// Returns `not_open` for an absent graph and `graph_changed` for a stale revision.
    ///
    /// # Panics
    ///
    /// Panics when the cache lock is poisoned.
    pub(crate) fn read_versioned_with_session<T>(
        &self,
        path: &str,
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

        Ok(CachedGraphRead {
            value,
            revision: version.revision,
            session,
        })
    }

    /// Reject a response whose graph revision changed while its data was computed.
    pub(crate) fn require_revision(&self, path: &str, revision: u64) -> Result<(), TrunkError> {
        self.read_versioned(path, Some(revision), |_, _| ())
    }
}

/// Which publication a graph read saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphVersion {
    pub revision: u64,
    /// Whether the cache vouches that the graph shows the repository as it
    /// stands. A local change the watcher reported, or a capture that raced a
    /// ref move, leaves it false until the next rebuild publishes.
    pub checked: bool,
}

pub(crate) struct CachedGraphRead<T> {
    pub value: T,
    pub revision: u64,
    pub session: u64,
}
