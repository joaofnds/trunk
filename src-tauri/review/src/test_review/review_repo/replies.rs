use super::ReviewRepo;
use crate::channel::Channel;
use crate::delivery::Delivery;
use crate::reviewdb::ids::{ReplyId, ThreadId};
use crate::reviewdb::replies::{self, Reply};

impl ReviewRepo {
    pub(crate) fn reply(&self, thread: &ThreadId) -> ReplyId {
        self.reply_from(Channel::Human, Delivery::Send, thread, 1_001)
    }

    pub(crate) fn hold_reply(&self, thread: &ThreadId) -> ReplyId {
        self.reply_from(Channel::Human, Delivery::Hold, thread, 1_001)
    }

    pub(crate) fn agent_reply(&self, thread: &ThreadId) -> ReplyId {
        self.reply_from(Channel::Agent, Delivery::Send, thread, 1_001)
    }

    pub(crate) fn reply_from(
        &self,
        from: Channel,
        delivery: Delivery,
        thread: &ThreadId,
        now: i64,
    ) -> ReplyId {
        self.store
            .write(|transaction| {
                replies::add(
                    transaction,
                    &self.canonical,
                    thread,
                    "a reply",
                    from,
                    delivery,
                    now,
                )
            })
            .unwrap()
    }

    pub(crate) fn delete_reply(&self, id: &ReplyId) {
        self.store
            .write(|transaction| replies::delete(transaction, &self.canonical, id))
            .unwrap();
    }

    /// Returns how many replies that changed.
    pub(crate) fn mark_seen(&self, replies: &[ReplyId]) -> usize {
        self.store
            .write(|transaction| replies::mark_seen(transaction, &self.canonical, replies))
            .unwrap()
    }

    pub(crate) fn replies(&self, thread: &ThreadId) -> Vec<Reply> {
        self.list_replies(Channel::Human, thread)
    }

    pub(crate) fn replies_shown_to(&self, reader: Channel, thread: &ThreadId) -> Vec<ReplyId> {
        self.list_replies(reader, thread)
            .into_iter()
            .map(|reply| reply.id)
            .collect()
    }

    fn list_replies(&self, reader: Channel, thread: &ThreadId) -> Vec<Reply> {
        self.store
            .read(|connection| {
                replies::list_for_threads(connection, std::slice::from_ref(thread), reader)
            })
            .unwrap()
            .remove(thread)
            .unwrap_or_default()
    }
}
