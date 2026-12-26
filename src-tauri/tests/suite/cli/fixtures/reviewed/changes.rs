use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::{ReplyId, ThreadId};
use trunk_review::reviewdb::{replies, reviews, threads};
use trunk_review::thread_state::ThreadState;

use crate::cli::fixtures::reviewed::Reviewed;

/// What someone does in the window, after the note was left.
impl Reviewed {
    pub(crate) fn settle(&self, thread: &ThreadId) {
        self.store
            .write(|tx| {
                threads::set_state(
                    tx,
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
            .write(|tx| threads::delete(tx, &self.canonical, thread))
            .unwrap();
    }

    pub(crate) fn send(&self) {
        self.store
            .write(|tx| reviews::send_batch(tx, &self.canonical, &self.sent, 900))
            .unwrap();
    }

    pub(crate) fn reply(&self, thread: &ThreadId, text: &str) -> ReplyId {
        self.reply_with(Delivery::Send, thread, text)
    }

    pub(crate) fn hold_reply(&self, thread: &ThreadId, text: &str) {
        self.reply_with(Delivery::Hold, thread, text);
    }

    fn reply_with(&self, delivery: Delivery, thread: &ThreadId, text: &str) -> ReplyId {
        self.store
            .write(|tx| {
                replies::add(
                    tx,
                    &self.canonical,
                    thread,
                    text,
                    Channel::Human,
                    delivery,
                    700,
                )
            })
            .unwrap()
    }

    pub(crate) fn delete_reply(&self, reply: &ReplyId) {
        self.store
            .write(|tx| replies::delete(tx, &self.canonical, reply))
            .unwrap();
    }

    /// Returns how many it had not shown before.
    pub(crate) fn show_replies(&self, shown: &[ReplyId]) -> usize {
        self.store
            .write(|tx| replies::mark_seen(tx, &self.canonical, shown))
            .unwrap()
    }

    pub(crate) fn archive(&self) {
        self.store
            .write(|tx| reviews::archive(tx, &self.canonical, &self.sent, 900))
            .unwrap();
    }

    pub(crate) fn unarchive(&self) {
        self.store
            .write(|tx| reviews::unarchive(tx, &self.canonical, &self.sent, 901))
            .unwrap();
    }
}
