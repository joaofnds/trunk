use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use git2::Oid;

use super::grafts::Grafts;
use crate::commit::{Signature, body, summary};
use crate::error::TrunkError;
use crate::graph_input::CommitFacts;

/// What one open repository's captures have read, so each reads only what the last did not.
///
/// Every command opens a repository handle of its own, and a fresh handle has an empty
/// object cache, so without a memo every capture reads the whole history again.
///
/// Whoever holds the repository open holds its memo, and dropping the memo is what frees
/// the commits, so a capture still running when the repository closes keeps nothing alive.
#[derive(Default)]
pub struct CommitMemo(Mutex<Option<Arc<Walk>>>);

impl std::fmt::Debug for CommitMemo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let commits = self.lock().as_ref().map_or(0, |walk| walk.commits.len());
        f.debug_struct("CommitMemo")
            .field("commits", &commits)
            .finish()
    }
}

impl CommitMemo {
    /// What the last capture walked, when it was read under exactly `grafts`.
    pub(super) fn remembered(&self, grafts: &Grafts) -> Option<Arc<Walk>> {
        self.lock()
            .as_ref()
            .filter(|walk| walk.grafts == *grafts)
            .cloned()
    }

    pub(super) fn keep(&self, walk: Walk) {
        // The guard is a temporary, so the walk this replaces is freed after the lock is
        // released rather than under it.
        let replaced = self.lock().replace(Arc::new(walk));
        drop(replaced);
    }

    fn lock(&self) -> MutexGuard<'_, Option<Arc<Walk>>> {
        // A walk is replaced whole, never edited in place, so a panic cannot leave one torn.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The commits one capture walked, and the graft files it read them under.
pub(super) struct Walk {
    pub(super) grafts: Grafts,
    pub(super) commits: WalkedCommits,
}

pub(super) type WalkedCommits = HashMap<Oid, Arc<WalkedCommit>>;

/// Everything a capture reads from one commit. A commit never changes, so what one
/// capture read answers every later capture of the same repository, for as long as the
/// graft files it was read under stay as they were.
pub(super) struct WalkedCommit {
    pub(super) parents: Vec<Oid>,
    pub(super) committer_time: i64,
    pub(super) facts: Arc<CommitFacts>,
}

impl WalkedCommit {
    pub(super) fn read(repo: &git2::Repository, oid: Oid) -> Result<Arc<Self>, TrunkError> {
        let commit = repo.find_commit(oid)?;
        let author = Signature::of(&commit.author());
        let facts = CommitFacts {
            summary: summary(&commit),
            body: body(&commit),
            author_name: author.name,
            author_email: author.email,
            author_timestamp: author.time,
        };

        Ok(Arc::new(Self {
            parents: commit.parent_ids().collect(),
            committer_time: commit.time().seconds(),
            facts: Arc::new(facts),
        }))
    }
}
