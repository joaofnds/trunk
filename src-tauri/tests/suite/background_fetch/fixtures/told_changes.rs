use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use trunk_lib::watcher::RepoChanged;

/// Every change the window was told of, oldest first.
///
/// A test waits on this record rather than on a listener of its own, since Tauri
/// calls the listeners of one event in no fixed order, and a test woken by its own
/// could read the record before the change is in it.
#[derive(Clone, Default)]
pub(crate) struct ToldChanges(Arc<Told>);

#[derive(Default)]
struct Told {
    changes: Mutex<Vec<RepoChanged>>,
    added: Condvar,
}

impl ToldChanges {
    pub(crate) fn record(&self, change: RepoChanged) {
        self.0.changes.lock().unwrap().push(change);
        self.0.added.notify_all();
    }

    pub(crate) fn all(&self) -> Vec<RepoChanged> {
        self.0.changes.lock().unwrap().clone()
    }

    /// Whether a change that `wanted` picks is told after the first `seen`, before
    /// `limit` has passed.
    pub(crate) fn told_within(
        &self,
        limit: Duration,
        seen: usize,
        wanted: impl Fn(&RepoChanged) -> bool,
    ) -> bool {
        let (told, wait) = self
            .0
            .added
            .wait_timeout_while(self.0.changes.lock().unwrap(), limit, |changes| {
                !changes[seen..].iter().any(&wanted)
            })
            .unwrap();
        drop(told);

        !wait.timed_out()
    }
}
