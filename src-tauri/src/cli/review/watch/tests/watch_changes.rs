use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId, ThreadId};
use trunk_review::reviewdb::reviews::ReviewState;
use trunk_review::target::Target;
use trunk_review::thread_state::ThreadState;

use crate::cli::review::json::TargetJson;
use crate::cli::review::watch::change::WatchChange;

pub(super) fn event_name(change: &WatchChange) -> String {
    let line = serde_json::to_value(change).unwrap();
    line["event"].as_str().unwrap().to_string()
}

pub(super) fn changes_that_ask_for_an_answer() -> [WatchChange; 6] {
    let (review, thread, reply) = (ReviewId::from("R"), ThreadId::from("T"), ReplyId::from("P"));

    [
        WatchChange::ReviewAdded {
            review: review.clone(),
            title: String::new(),
            state: ReviewState::Open,
        },
        WatchChange::ThreadAdded {
            review: review.clone(),
            thread: thread.clone(),
            state: ThreadState::Open,
            text: String::new(),
            target: TargetJson::of(&Target::None),
        },
        WatchChange::ThreadEdited {
            review: review.clone(),
            thread: thread.clone(),
            text: String::new(),
        },
        WatchChange::ThreadStateChanged {
            review: review.clone(),
            thread: thread.clone(),
            from: ThreadState::Addressed,
            to: ThreadState::Open,
        },
        WatchChange::ReplyAdded {
            review: review.clone(),
            thread: thread.clone(),
            reply: reply.clone(),
            channel: Channel::Human,
            text: String::new(),
        },
        WatchChange::ReplyEdited {
            review,
            thread,
            reply,
            text: String::new(),
        },
    ]
}
