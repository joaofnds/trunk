use std::slice::from_ref;

use trunk_git::commit_id::CommitId;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::replies::Reply;
use trunk_review::reviewdb::{history, replies, threads};
use trunk_review::thread_state::ThreadState;

use crate::cli::fixtures::reviewed::Reviewed;

impl Reviewed {
    pub(crate) fn state_of(&self, thread: &ThreadId) -> ThreadState {
        self.store
            .read(|connection| threads::list_for_review(connection, &self.sent, Channel::Human))
            .unwrap()
            .into_iter()
            .find(|kept| kept.id == *thread)
            .unwrap()
            .state
    }

    pub(crate) fn commits_named_on(&self, thread: &ThreadId) -> Vec<Option<CommitId>> {
        self.store
            .read(|connection| history::list_for_threads(connection, from_ref(thread)))
            .unwrap()
            .remove(thread)
            .unwrap_or_default()
            .into_iter()
            .map(|change| change.commit)
            .collect()
    }

    pub(crate) fn replies_to(&self, thread: &ThreadId) -> Vec<Reply> {
        self.store
            .read(|connection| {
                replies::list_for_threads(connection, from_ref(thread), Channel::Human)
            })
            .unwrap()
            .remove(thread)
            .unwrap_or_default()
    }
}
