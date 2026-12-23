//! The reviews an agent can read, as one instant of the store held them.
//!
//! A snapshot holds everything an event may need to say, so comparing two is
//! enough. Its maps are ordered, which is what orders the events.

use std::collections::BTreeMap;
use std::path::Path;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::replies::Reply;
use trunk_review::reviewdb::reviews::{self, Review, ReviewState};
use trunk_review::reviewdb::threads::{self, Thread};
use trunk_review::types::Channel;

/// By review id.
pub(super) type Snapshot = BTreeMap<String, ReviewSnap>;

pub(super) struct ReviewSnap {
    /// An archived review is kept as a bare marker with no content, so
    /// its leaving reads as archived rather than deleted.
    pub(super) archived: bool,
    pub(super) title: String,
    pub(super) state: ReviewState,
    pub(super) threads: BTreeMap<String, ThreadSnap>,
}

pub(super) struct ThreadSnap {
    pub(super) thread: Thread,
    pub(super) replies: BTreeMap<String, Reply>,
}

impl ThreadSnap {
    /// The commit the thread sits on: its anchor's, or a commit note's own.
    pub(super) fn commit(&self) -> Option<&str> {
        self.thread
            .anchor
            .as_ref()
            .map(|anchor| anchor.commit_oid.as_str())
            .or(self.thread.commit_oid.as_deref())
    }
}

/// The reviews the agent was sent in this repository. An unsent one is left
/// out, so its edits are never reported.
pub(super) fn read(store: &Store, canonical: &Path) -> Result<Snapshot, TrunkError> {
    store.read(|conn| {
        let mut snapshot = Snapshot::new();
        for review in reviews::list(conn, canonical)? {
            if review.sent_thread_count == 0 {
                continue;
            }

            let threads = if review.archived {
                Vec::new()
            } else {
                threads::list_with_replies(conn, &review.id, Channel::Agent)?
            };
            snapshot.insert(review.id.clone(), ReviewSnap::new(review, threads));
        }

        Ok(snapshot)
    })
}

impl ReviewSnap {
    fn new(review: Review, threads: Vec<(Thread, Vec<Reply>)>) -> Self {
        Self {
            archived: review.archived,
            title: review.title,
            state: review.state,
            threads: threads
                .into_iter()
                .map(|(thread, replies)| (thread.id.clone(), ThreadSnap::new(thread, replies)))
                .collect(),
        }
    }
}

impl ThreadSnap {
    fn new(thread: Thread, replies: Vec<Reply>) -> Self {
        Self {
            thread,
            replies: replies
                .into_iter()
                .map(|reply| (reply.id.clone(), reply))
                .collect(),
        }
    }
}
