use trunk_git::commit_id::CommitId;

use super::ReviewRepo;
use crate::channel::Channel;
use crate::contents::{StoredContents, StoredReviews, StoredThread};
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::threads::{self, Thread};
use crate::submission::submit;
use crate::test_review::{self, Comment};
use crate::thread_state::ThreadState;

impl ReviewRepo {
    pub(crate) fn submit(&self, comment: Comment, now: i64) -> ThreadId {
        submit(&self.store, &self.canonical, comment.into(), now).unwrap()
    }

    pub(crate) fn comment(&self, text: &str) -> ThreadId {
        self.submit(Comment::saying(text).on_some_code(), 1_000)
    }

    pub(crate) fn hold(&self, text: &str) -> ThreadId {
        self.submit(Comment::saying(text).on_some_code().held(), 1_000)
    }

    pub(crate) fn comment_on(&self, commit: CommitId, now: i64) -> ThreadId {
        let comment = Comment::saying("about the commit").on_lines_in(commit, "a.txt", 1..=1);

        self.submit(comment, now)
    }

    /// Whether that review is the active one or not.
    pub(crate) fn comment_in(&self, review: &ReviewId, comment: Comment) -> ThreadId {
        self.store
            .write(|transaction| threads::insert(transaction, review, comment.into(), 1_000))
            .unwrap()
    }

    pub(crate) fn threads(&self) -> Vec<StoredThread> {
        StoredReviews::read(&self.store, &self.canonical)
            .unwrap()
            .active
            .map(|contents| contents.threads)
            .unwrap_or_default()
    }

    pub(crate) fn threads_of(&self, review: &ReviewId) -> Vec<StoredThread> {
        StoredContents::of_review(&self.store, &self.canonical, review.clone())
            .unwrap()
            .threads
    }

    pub(crate) fn thread(&self, id: &ThreadId) -> StoredThread {
        self.threads()
            .into_iter()
            .find(|stored| stored.thread.id == *id)
            .expect("the active review holds the thread")
    }

    pub(crate) fn only_thread(&self) -> Thread {
        self.threads().remove(0).thread
    }

    pub(crate) fn threads_shown_to(&self, reader: Channel, review: &ReviewId) -> Vec<ThreadId> {
        self.store
            .read(|connection| threads::list_for_review(connection, review, reader))
            .unwrap()
            .into_iter()
            .map(|thread| thread.id)
            .collect()
    }

    /// As the one who may: the agent says a thread is addressed, the user everything else.
    pub(crate) fn mark(&self, thread: &ThreadId, state: ThreadState, now: i64) {
        let from = match state {
            ThreadState::Addressed => Channel::Agent,
            ThreadState::Open | ThreadState::Done | ThreadState::Dismissed => Channel::Human,
        };

        self.store
            .write(|transaction| {
                threads::set_state(transaction, &self.canonical, thread, state, from, now)
            })
            .unwrap();
    }

    pub(crate) fn edit_comment(&self, thread: &ThreadId, text: &str, now: i64) {
        self.store
            .write(|transaction| threads::edit(transaction, &self.canonical, thread, text, now))
            .unwrap();
    }

    pub(crate) fn mark_stale(&self, thread: &ThreadId) {
        test_review::mark_stale(&self.store, thread);
    }

    pub(crate) fn delete_thread(&self, id: &ThreadId) {
        self.store
            .write(|transaction| threads::delete(transaction, &self.canonical, id))
            .unwrap();
    }
}
