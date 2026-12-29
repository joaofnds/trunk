use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use trunk_git::graph_input::RefVisibility;

use crate::repo_path::RepoPath;

#[derive(Default)]
pub struct RefVisibilityState(pub(super) Arc<Mutex<HashMap<RepoPath, RefVisibility>>>);

impl RefVisibilityState {
    #[must_use]
    pub(crate) fn get(&self, path: &RepoPath) -> RefVisibility {
        self.0
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn set(&self, path: RepoPath, visibility: RefVisibility) {
        self.0.lock().unwrap().insert(path, visibility);
    }
}
