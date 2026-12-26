use std::slice::from_ref;

use trunk_git::commit_id::CommitId;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::replies::Reply;
use trunk_review::reviewdb::{history, replies, threads};
use trunk_review::thread_state::ThreadState;

use crate::cli::fixtures::reviewed::Reviewed;

/// What the store keeps of what a command wrote.
impl Reviewed {
    pub(crate) fn state_of(&self, thread: &ThreadId) -> ThreadState {
        self.store
            .read(|conn| threads::list_for_review(conn, &self.sent, Channel::Human))
            .unwrap()
            .into_iter()
            .find(|kept| kept.id == *thread)
            .unwrap()
            .state
    }

    /// The commit each change of its state names.
    pub(crate) fn commits_named_on(&self, thread: &ThreadId) -> Vec<Option<CommitId>> {
        self.store
            .read(|conn| history::list_for_threads(conn, from_ref(thread)))
            .unwrap()
            .remove(thread)
            .unwrap_or_default()
            .into_iter()
            .map(|change| change.commit)
            .collect()
    }

    pub(crate) fn replies_to(&self, thread: &ThreadId) -> Vec<Reply> {
        self.store
            .read(|conn| replies::list_for_threads(conn, from_ref(thread), Channel::Human))
            .unwrap()
            .remove(thread)
            .unwrap_or_default()
    }
}
