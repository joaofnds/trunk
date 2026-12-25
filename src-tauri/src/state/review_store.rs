use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use trunk_review::reviewdb::Store;

use crate::event::Event;

/// Carries the repository whose reviews changed, or `None` where the writer could not say.
pub(crate) const REVIEWS_CHANGED: Event<Option<String>> = Event::named("reviews-changed");

/// The persistent review store, opened once on first use.
///
/// Opening is fallible — a store newer than this build is refused, an unreadable
/// one is quarantined — and there is no window to report into during `setup()`,
/// so the open is deferred to the first command that needs it.
pub(crate) struct ReviewStoreState(pub StoreSlot);

/// The store handle, shared so the open can run on the blocking pool rather than
/// the async runtime.
#[derive(Default)]
pub(crate) struct StoreSlot(Arc<Mutex<Option<Arc<Store>>>>);

impl StoreSlot {
    #[must_use]
    pub(crate) fn clone_handle(&self) -> Arc<Mutex<Option<Arc<Store>>>> {
        Arc::clone(&self.0)
    }
}

/// The repos whose snapshot pins have been swept in this process.
///
/// The sweep belongs at app start, but the review store is opened lazily and
/// per repo, so "start" here means the first review command to touch a repo.
/// Sweeping on every command instead would make each comment wait for ref I/O.
#[derive(Default)]
pub struct SweptRepos(Arc<Mutex<HashSet<PathBuf>>>);

impl SweptRepos {
    /// A handle the blocking pool can own, mirroring `StoreSlot`.
    #[must_use]
    pub(crate) fn clone_handle(&self) -> Self {
        Self(Arc::clone(&self.0))
    }

    /// True the first time it is asked about a repo, false forever after.
    #[must_use]
    pub(crate) fn claim(&self, canonical: &Path) -> bool {
        self.0.lock().unwrap().insert(canonical.to_path_buf())
    }
}
