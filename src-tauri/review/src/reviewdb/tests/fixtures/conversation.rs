use crate::channel::Channel;
use crate::delivery::Delivery;
use crate::reviewdb::ids::ThreadId;
use crate::reviewdb::tests::fixtures::sent_thread::a_sent_thread;
use crate::reviewdb::threads;
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;

pub(crate) struct Conversation {
    repo: ReviewRepo,
    thread: ThreadId,
}

impl Conversation {
    pub(crate) fn started() -> Self {
        let (repo, thread) = a_sent_thread(ThreadState::Open);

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
        self.repo.send(&self.repo.only_review().id, now);
    }

    pub(crate) fn reviewer_edits_the_comment(&self, now: i64) {
        self.repo.edit_comment(&self.thread, "sharper", now);
    }

    pub(crate) fn agent_marks_it_addressed(&self, now: i64) {
        self.repo.mark(&self.thread, ThreadState::Addressed, now);
    }

    pub(crate) fn reviewer_reopens_it(&self, now: i64) {
        self.repo.mark(&self.thread, ThreadState::Open, now);
    }

    pub(crate) fn last_action(&self) -> Channel {
        self.repo
            .store
            .read(|connection| threads::last_action(connection, &self.thread))
            .unwrap()
    }

    fn reply(&self, from: Channel, delivery: Delivery, now: i64) {
        self.repo.reply_from(from, delivery, &self.thread, now);
    }
}
