use trunk_git::commit_id::CommitId;
use trunk_review::anchor::Anchor;
use trunk_review::channel::Channel;
use trunk_review::content_pin::ContentPin;
use trunk_review::contents::StoredThread;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::threads::Thread;
use trunk_review::target::Target;
use trunk_review::test_review::{lines_of, run_of};
use trunk_review::thread_state::ThreadState;

use super::COMMENTED_AT;

pub(super) fn stored(target: Target) -> StoredThread {
    let thread = Thread {
        id: ThreadId::from("T"),
        review_id: ReviewId::from("R"),
        text: "why".to_owned(),
        target,
        cached_excerpt: Some("plain".to_owned()),
        state: ThreadState::Open,
        stale: true,
        channel: Channel::Human,
        resolved_start_line: Some(4),
        created_at: COMMENTED_AT,
        pending: true,
    };

    StoredThread {
        thread,
        replies: Vec::new(),
        history: Vec::new(),
        follows: Vec::new(),
    }
}

pub(super) fn anchor() -> Anchor {
    Anchor {
        commit_oid: CommitId::repeating('a'),
        lines: lines_of("notes.unknown", 3..=5),
    }
}

pub(super) fn pin() -> ContentPin {
    ContentPin {
        file_path: "notes.unknown".to_owned(),
        block: "plain".to_owned(),
        ordinal: 1,
        span: run_of(4..=4).into(),
    }
}
