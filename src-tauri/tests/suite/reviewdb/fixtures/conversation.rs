use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::{replies, reviews, threads};
use trunk_review::thread_state::ThreadState;

use super::review_repo::ReviewRepo;
use super::stored::only_review;

/// A comment the reviewer sent at 1,000, and what each side does with it after.
pub(crate) struct Conversation {
    repo: ReviewRepo,
    thread: ThreadId,
}

impl Conversation {
    pub(crate) fn started() -> Self {
        let repo = ReviewRepo::new();
        let thread = repo.comment("a comment");

        Self { repo, thread }
    }

    pub(crate) fn agent_replies(&self, now: i64) {
        self.reply(Channel::Agent, Delivery::Send, now);
    }

    pub(crate) fn reviewer_replies(&self, now: i64) {
        self.reply(Channel::Human, Delivery::Send, now);
    }

    pub(crate) fn reviewer_holds_a_reply(&self, now: i64) {
        self.reply(Channel::Human, Delivery::Hold, now);
    }

    pub(crate) fn reviewer_sends_what_was_held(&self, now: i64) {
        let review = only_review(&self.repo.store, &self.repo.canonical).id;
        self.repo
            .store
            .write(|tx| reviews::send_batch(tx, &self.repo.canonical, &review, now))
            .unwrap();
    }

    pub(crate) fn reviewer_edits_the_comment(&self, now: i64) {
        self.repo
            .store
            .write(|tx| threads::edit(tx, &self.repo.canonical, &self.thread, "sharper", now))
            .unwrap();
    }

    pub(crate) fn agent_marks_it_addressed(&self, now: i64) {
        self.set_state(ThreadState::Addressed, Channel::Agent, now);
    }

    pub(crate) fn reviewer_reopens_it(&self, now: i64) {
        self.set_state(ThreadState::Open, Channel::Human, now);
    }

    pub(crate) fn last_action(&self) -> Channel {
        self.repo
            .store
            .read(|conn| threads::last_action(conn, &self.thread))
            .unwrap()
    }

    fn reply(&self, from: Channel, delivery: Delivery, now: i64) {
        let canonical = &self.repo.canonical;
        self.repo
            .store
            .write(|tx| replies::add(tx, canonical, &self.thread, "a reply", from, delivery, now))
            .unwrap();
    }

    fn set_state(&self, state: ThreadState, from: Channel, now: i64) {
        let canonical = &self.repo.canonical;
        self.repo
            .store
            .write(|tx| threads::set_state(tx, canonical, &self.thread, state, from, now))
            .unwrap();
    }
}
