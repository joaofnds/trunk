//! What `watch` reports: one event for each thing that changed.

use crate::cli::review::json::PinJson;
use serde::Serialize;
use trunk_review::anchor::Anchor;
use trunk_review::channel::Channel;
use trunk_review::reviewdb::reviews::ReviewState;
use trunk_review::thread_state::ThreadState;

/// One NDJSON line of `watch --json`. Additive evolution: fields and
/// variants may appear and existing ones keep their meaning, save the one
/// break `docs/review-cli.md` records for the review lifecycle.
#[derive(Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub(super) enum WatchChange {
    ReviewAdded {
        review: String,
        title: String,
        state: ReviewState,
    },
    ReviewRetitled {
        review: String,
        title: String,
    },
    ReviewStateChanged {
        review: String,
        from: ReviewState,
        to: ReviewState,
    },
    ReviewDeleted {
        review: String,
    },
    ReviewArchived {
        review: String,
    },
    ThreadAdded {
        review: String,
        thread: String,
        state: ThreadState,
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        anchor: Option<Anchor>,
        #[serde(skip_serializing_if = "Option::is_none")]
        commit_oid: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        content_pin: Option<PinJson>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        whole_file: bool,
    },
    ThreadEdited {
        review: String,
        thread: String,
        text: String,
    },
    ThreadStateChanged {
        review: String,
        thread: String,
        from: ThreadState,
        to: ThreadState,
    },
    ThreadStaleChanged {
        review: String,
        thread: String,
        stale: bool,
    },
    /// The thread's commit was rewritten and the thread moved to the copy,
    /// at the lines its code now sits on when it has lines.
    ThreadFollowed {
        review: String,
        thread: String,
        from: String,
        to: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        start_line: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        end_line: Option<u32>,
    },
    ThreadDeleted {
        review: String,
        thread: String,
    },
    ReplyAdded {
        review: String,
        thread: String,
        reply: String,
        channel: Channel,
        text: String,
    },
    ReplyEdited {
        review: String,
        thread: String,
        reply: String,
        text: String,
    },
    ReplyDeleted {
        review: String,
        thread: String,
        reply: String,
    },
}

impl WatchChange {
    pub(super) fn review(&self) -> &str {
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
