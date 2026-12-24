//! What one review holds, as the store has it at one moment.

use std::path::Path;

use rusqlite::Connection;
use trunk_git::error::TrunkError;

use crate::channel::Channel;
use crate::commit_set::CommitSet;
use crate::reviewdb::follows::{self, Followed};
use crate::reviewdb::history::{self, StateChange};
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::replies::Reply;
use crate::reviewdb::reviews;
use crate::reviewdb::threads::{self, Thread};

pub struct StoredContents {
    pub review_id: ReviewId,
    pub threads: Vec<StoredThread>,
    /// Whether the review holds a batch of comments the user has not sent.
    pub batch_held: bool,
    pub commits: CommitSet,
}

/// A thread with all that happened to it, each list oldest first.
pub struct StoredThread {
    pub thread: Thread,
    pub replies: Vec<Reply>,
    pub history: Vec<StateChange>,
    pub follows: Vec<Followed>,
}

impl StoredContents {
    /// What `review_id`, one of the repository's reviews, holds for its user to read.
    ///
    /// # Errors
    ///
    /// Returns the store's error when a read fails.
    pub fn read(
        conn: &Connection,
        repo_path: &Path,
        review_id: ReviewId,
    ) -> Result<Self, TrunkError> {
        Ok(Self {
            threads: threads_of(conn, &review_id)?,
            batch_held: reviews::holds_batch(conn, &review_id)?,
            commits: CommitSet::read(conn, repo_path, &review_id)?,
            review_id,
        })
    }
}

fn threads_of(conn: &Connection, review_id: &ReviewId) -> Result<Vec<StoredThread>, TrunkError> {
    let listed = threads::list_with_replies(conn, review_id, Channel::Human)?;
    let ids: Vec<ThreadId> = listed.iter().map(|(thread, _)| thread.id.clone()).collect();
    let mut histories = history::list_for_threads(conn, &ids)?;
    let mut follows = follows::list_for_threads(conn, &ids)?;

    Ok(listed
        .into_iter()
        .map(|(thread, replies)| StoredThread {
            history: histories.remove(&thread.id).unwrap_or_default(),
            follows: follows.remove(&thread.id).unwrap_or_default(),
            thread,
            replies,
        })
        .collect())
}
