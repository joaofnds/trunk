use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use trunk_git::graph_input::RefVisibility;

/// The refs each open repository has hidden from its graph.
///
/// Keyed by the repo path the frontend uses, mirroring `CommitCache`. The frontend loads the
/// stored value from prefs when it opens a repository and pushes it here; every rebuild site
/// then reads it, so a graph rebuilt after a commit, a checkout or a stash keeps the same
/// refs hidden as the one on screen.
///
/// A repository absent from the map has hidden nothing, which is what an unopened one and
/// one with no stored preference both get.
#[derive(Default)]
pub struct RefVisibilityState(pub(super) Arc<Mutex<HashMap<String, RefVisibility>>>);

impl RefVisibilityState {
    /// The refs `path` has hidden. A repository with none gets the empty set.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    #[must_use]
    pub fn get(&self, path: &str) -> RefVisibility {
        self.0
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .unwrap_or_default()
    }

    /// Seed the hidden set for a test that drives graph publication separately.
    ///
    /// # Panics
    ///
    /// Panics when the lock is poisoned.
    #[cfg(any(test, feature = "test-util"))]
    pub fn set(&self, path: String, visibility: RefVisibility) {
        self.0.lock().unwrap().insert(path, visibility);
    }
}
