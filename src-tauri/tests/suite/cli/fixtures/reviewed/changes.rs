use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::{ReplyId, ThreadId};
use trunk_review::reviewdb::{replies, reviews, threads};
use trunk_review::thread_state::ThreadState;

use crate::cli::fixtures::reviewed::Reviewed;

impl Reviewed {
    pub(crate) fn settle(&self, thread: &ThreadId) {
        self.store
            .write(|transaction| {
                threads::set_state(
                    transaction,
                    &self.canonical,
                    thread,
                    ThreadState::Done,
                    Channel::Human,
                    900,
                )
            })
            .unwrap();
    }

    pub(crate) fn delete_thread(&self, thread: &ThreadId) {
        self.store
            .write(|transaction| threads::delete(transaction, &self.canonical, thread))
            .unwrap();
    }

    pub(crate) fn send(&self) {
        self.store
            .write(|transaction| reviews::send_batch(transaction, &self.canonical, &self.sent, 900))
            .unwrap();
    }

    pub(crate) fn reply(&self, thread: &ThreadId, text: &str) -> ReplyId {
        self.reply_from(Channel::Human, Delivery::Send, thread, text)
    }

    pub(crate) fn hold_reply(&self, thread: &ThreadId, text: &str) {
        self.reply_from(Channel::Human, Delivery::Hold, thread, text);
    }

    pub(crate) fn agent_reply(&self, thread: &ThreadId, text: &str) -> ReplyId {
        self.reply_from(Channel::Agent, Delivery::Send, thread, text)
    }

    fn reply_from(
        &self,
        channel: Channel,
        delivery: Delivery,
        thread: &ThreadId,
        text: &str,
    ) -> ReplyId {
        self.store
            .write(|transaction| {
                replies::add(
                    transaction,
                    &self.canonical,
                    thread,
                    text,
                    channel,
                    delivery,
                    700,
                )
            })
            .unwrap()
    }

    pub(crate) fn delete_reply(&self, reply: &ReplyId) {
        self.store
            .write(|transaction| replies::delete(transaction, &self.canonical, reply))
            .unwrap();
    }

    /// Returns how many replies it had not shown before.
    pub(crate) fn show_replies(&self, shown: &[ReplyId]) -> usize {
        self.store
            .write(|transaction| replies::mark_seen(transaction, &self.canonical, shown))
            .unwrap()
    }

    pub(crate) fn archive(&self) {
        self.store
            .write(|transaction| reviews::archive(transaction, &self.canonical, &self.sent, 900))
            .unwrap();
    }

    pub(crate) fn unarchive(&self) {
        self.store
            .write(|transaction| reviews::unarchive(transaction, &self.canonical, &self.sent, 901))
            .unwrap();
    }
}
