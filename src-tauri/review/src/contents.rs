use std::path::Path;

use rusqlite::Connection;
use trunk_git::error::TrunkError;

use crate::channel::Channel;
use crate::commit_set::CommitSet;
use crate::reviewdb::Store;
use crate::reviewdb::follows::{self, Followed};
use crate::reviewdb::history::{self, StateChange};
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::replies::Reply;
use crate::reviewdb::reviews::{self, Review};
use crate::reviewdb::snapshots::{self, RepoSnapshots};
use crate::reviewdb::threads::{self, Thread};

pub struct StoredReviews {
    pub reviews: Vec<Review>,
    pub active: Option<StoredContents>,
    pub snapshots: RepoSnapshots,
}

impl StoredReviews {
    /// # Errors
    ///
    /// Returns the store's error when a read fails.
    pub fn read(store: &Store, repo_path: &Path) -> Result<Self, TrunkError> {
        store.read(|connection| {
            let active = reviews::active(connection, repo_path)?
                .map(|id| StoredContents::read(connection, repo_path, id))
                .transpose()?;

            Ok(Self {
                reviews: reviews::list(connection, repo_path)?,
                active,
                snapshots: snapshots::get(connection, repo_path)?,
            })
        })
    }
}

pub struct StoredContents {
    pub review_id: ReviewId,
    pub threads: Vec<StoredThread>,
    pub batch_held: bool,
    pub commits: CommitSet,
}

pub struct StoredThread {
    pub thread: Thread,
    pub replies: Vec<Reply>,
    pub history: Vec<StateChange>,
    pub follows: Vec<Followed>,
}

impl StoredContents {
    /// # Errors
    ///
    /// Returns `not_found` when `review_id` names no review of `repo_path`, and the store's
    /// error when a read fails.
    pub fn of_review(
        store: &Store,
        repo_path: &Path,
        review_id: ReviewId,
    ) -> Result<Self, TrunkError> {
        store.read(|connection| {
            reviews::belongs_to(connection, repo_path, &review_id)?;

            Self::read(connection, repo_path, review_id)
        })
    }

    fn read(
        connection: &Connection,
        repo_path: &Path,
        review_id: ReviewId,
    ) -> Result<Self, TrunkError> {
        Ok(Self {
            threads: threads_of(connection, &review_id)?,
            batch_held: reviews::holds_batch(connection, &review_id)?,
            commits: CommitSet::read(connection, repo_path, &review_id)?,
            review_id,
        })
    }
}

fn threads_of(
    connection: &Connection,
    review_id: &ReviewId,
) -> Result<Vec<StoredThread>, TrunkError> {
    let listed = threads::list_with_replies(connection, review_id, Channel::Human)?;
    let ids: Vec<ThreadId> = listed.iter().map(|(thread, _)| thread.id.clone()).collect();
    let mut histories = history::list_for_threads(connection, &ids)?;
    let mut follows = follows::list_for_threads(connection, &ids)?;

    let mut stored = Vec::with_capacity(listed.len());
    for (thread, replies) in listed {
        stored.push(StoredThread {
            history: histories.remove(&thread.id).unwrap_or_default(),
            follows: follows.remove(&thread.id).unwrap_or_default(),
            thread,
            replies,
        });
    }

    Ok(stored)
}
