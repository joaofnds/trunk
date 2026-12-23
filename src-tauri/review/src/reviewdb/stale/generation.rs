//! Which look at a repository is the newest one started.
//!
//! A pass reads the repository without holding a lock, so an older one can
//! finish after a newer one and must not write over what the newer one saw.

use crate::reviewdb::Store;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

/// What a pass looked at. A pass over the refs leaves the working tree's alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Looked {
    AtTheWorkingTree,
    AtTheRefs,
}

/// How many passes over each have started.
#[derive(Clone, Copy, Default)]
pub(super) struct Generation {
    working_tree: u64,
    refs: u64,
}

impl Generation {
    /// Whether nothing started a newer look at the same thing after `pass`.
    pub(super) const fn is_still(self, pass: Self, looked: Looked) -> bool {
        match looked {
            Looked::AtTheWorkingTree => self.working_tree == pass.working_tree,
            Looked::AtTheRefs => self.refs == pass.refs,
        }
    }
}

/// One repository's count, shared by every pass over it.
pub(super) struct Clock(Arc<Mutex<Generation>>);

impl Clock {
    pub(super) fn of(store: &Store, repo_path: &Path) -> Self {
        static CLOCKS: OnceLock<Clocks> = OnceLock::new();

        let key = Key {
            data_dir: store.data_dir.clone().into_boxed_path(),
            repo_path: repo_path.into(),
        };
        let mut clocks = CLOCKS.get_or_init(Clocks::default).lock().unwrap();
        clocks.retain(|_, clock| clock.strong_count() > 0);
        if let Some(clock) = clocks.get(&key).and_then(Weak::upgrade) {
            return Self(clock);
        }

        let clock = Arc::new(Mutex::new(Generation::default()));
        clocks.insert(key, Arc::downgrade(&clock));
        drop(clocks);

        Self(clock)
    }

    /// Start a pass over the working tree and the refs.
    pub(super) fn start_full(&self) -> Generation {
        let mut current = self.0.lock().unwrap();
        current.working_tree = current.working_tree.wrapping_add(1);
        current.refs = current.refs.wrapping_add(1);

        *current
    }

    /// Start a pass over the refs alone.
    pub(super) fn start_refs(&self) -> Generation {
        let mut current = self.0.lock().unwrap();
        current.refs = current.refs.wrapping_add(1);

        *current
    }

    /// The newest pass, with no newer one able to start while this is held. Hold
    /// it only across the short store write it protects.
    pub(super) fn hold(&self) -> MutexGuard<'_, Generation> {
        self.0.lock().unwrap()
    }
}

/// Weak, so closing a repository leaves nothing behind in the process.
type Clocks = Mutex<HashMap<Key, Weak<Mutex<Generation>>>>;

#[derive(Hash, PartialEq, Eq)]
struct Key {
    data_dir: Box<Path>,
    repo_path: Box<Path>,
}
