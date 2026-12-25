//! What `watch` reports: one event for each thing that changed.

use crate::cli::review::json::PinJson;
use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_review::anchor::Anchor;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId, ThreadId};
use trunk_review::reviewdb::reviews::ReviewState;
use trunk_review::thread_state::ThreadState;

/// One NDJSON line of `watch --json`. Additive evolution: fields and
/// variants may appear and existing ones keep their meaning, save the one
/// break `docs/review-cli.md` records for the review lifecycle.
#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub(super) enum WatchChange {
    ReviewAdded {
        review: ReviewId,
        title: String,
        state: ReviewState,
    },
    ReviewRetitled {
        review: ReviewId,
        title: String,
    },
    ReviewStateChanged {
        review: ReviewId,
        from: ReviewState,
        to: ReviewState,
    },
    ReviewDeleted {
        review: ReviewId,
    },
    ReviewArchived {
        review: ReviewId,
    },
    ThreadAdded {
        review: ReviewId,
        thread: ThreadId,
        state: ThreadState,
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        anchor: Option<Anchor>,
        #[serde(skip_serializing_if = "Option::is_none")]
        commit_oid: Option<CommitId>,
        #[serde(skip_serializing_if = "Option::is_none")]
        content_pin: Option<PinJson>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        whole_file: bool,
    },
    ThreadEdited {
        review: ReviewId,
        thread: ThreadId,
        text: String,
    },
    ThreadStateChanged {
        review: ReviewId,
        thread: ThreadId,
        from: ThreadState,
        to: ThreadState,
    },
    ThreadStaleChanged {
        review: ReviewId,
        thread: ThreadId,
        stale: bool,
    },
    /// The thread's commit was rewritten and the thread moved to the copy,
    /// at the lines its code now sits on when it has lines.
    ThreadFollowed {
        review: ReviewId,
        thread: ThreadId,
        from: CommitId,
        to: CommitId,
        #[serde(skip_serializing_if = "Option::is_none")]
        start_line: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        end_line: Option<u32>,
    },
    ThreadDeleted {
        review: ReviewId,
        thread: ThreadId,
    },
    ReplyAdded {
        review: ReviewId,
        thread: ThreadId,
        reply: ReplyId,
        channel: Channel,
        text: String,
    },
    ReplyEdited {
        review: ReviewId,
        thread: ThreadId,
        reply: ReplyId,
        text: String,
    },
    ReplyDeleted {
        review: ReviewId,
        thread: ThreadId,
        reply: ReplyId,
    },
}

impl WatchChange {
    pub(super) const fn review(&self) -> &ReviewId {
        match self {
            Self::ReviewAdded { review, .. }
            | Self::ReviewRetitled { review, .. }
            | Self::ReviewStateChanged { review, .. }
            | Self::ReviewDeleted { review }
            | Self::ReviewArchived { review }
            | Self::ThreadAdded { review, .. }
            | Self::ThreadEdited { review, .. }
            | Self::ThreadStateChanged { review, .. }
            | Self::ThreadStaleChanged { review, .. }
            | Self::ThreadFollowed { review, .. }
            | Self::ThreadDeleted { review, .. }
            | Self::ReplyAdded { review, .. }
            | Self::ReplyEdited { review, .. }
            | Self::ReplyDeleted { review, .. } => review,
        }
    }
}
