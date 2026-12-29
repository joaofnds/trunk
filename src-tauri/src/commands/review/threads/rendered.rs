use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_review::anchor::{Anchor, Source};
use trunk_review::channel::Channel;
use trunk_review::content_pin::ContentPin;
use trunk_review::contents::StoredThread;
use trunk_review::reviewdb::follows::Followed;
use trunk_review::reviewdb::history::StateChange;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId, ThreadId};
use trunk_review::reviewdb::replies::Reply;
use trunk_review::reviewdb::threads::Thread;
use trunk_review::target::Target;
use trunk_review::thread_state::ThreadState;
use ts_rs::TS;

use crate::markdown::{comment_on_one_line, render_comment_text};
use crate::markup::Markup;
use crate::syntax::{self, MergedSpan};

#[derive(Debug, Serialize, Clone, TS)]
#[ts(rename = "Thread")]
pub struct RenderedThread {
    pub id: ThreadId,
    pub review_id: ReviewId,
    pub text: String,
    pub anchor: Option<Anchor>,
    pub cached_excerpt: Option<String>,
    pub commit_oid: Option<CommitId>,
    pub content_pin: Option<ContentPin>,
    /// The frontend renders at this line and performs no occurrence search of its own, so
    /// the two sides cannot disagree about what an occurrence is.
    pub resolved_start_line: Option<u32>,
    pub state: ThreadState,
    pub stale: bool,
    pub channel: Channel,
    pub pending: bool,
    pub whole_file: bool,
    pub batch_held: bool,
    pub allowed_transitions: Vec<ThreadState>,
    pub text_html: Markup,
    pub folded_text: String,
    /// In the UTF-16 offsets the card slices by, over the line's code past the gutter a
    /// diff excerpt carries. Empty when there is no excerpt.
    pub excerpt_spans: Vec<Vec<MergedSpan>>,
    pub replies: Vec<RenderedReply>,
    pub history: Vec<StateChange>,
    pub follows: Vec<Followed>,
    /// Wall-clock seconds.
    pub created_at: i64,
}

#[derive(Debug, Serialize, Clone, TS)]
#[ts(rename = "Reply")]
pub struct RenderedReply {
    pub id: ReplyId,
    pub text: String,
    pub text_html: Markup,
    pub channel: Channel,
    pub created_at: i64,
    pub pending: bool,
    pub seen: bool,
}

/// The comments of a review that wait to be sent together.
#[derive(Debug, Clone, Copy)]
pub struct Batch {
    pub held: bool,
}

impl RenderedThread {
    #[must_use]
    pub fn of(stored: StoredThread, batch: Batch) -> Self {
        let StoredThread {
            thread,
            replies,
            history,
            follows,
        } = stored;
        let text_html = render_comment_text(&thread.text);
        let folded_text = comment_on_one_line(&thread.text);
        let excerpt_spans = excerpt_spans(&thread);

        Self {
            id: thread.id,
            review_id: thread.review_id,
            text: thread.text,
            anchor: thread.target.anchor().cloned(),
            cached_excerpt: thread.cached_excerpt,
            commit_oid: thread.target.noted_commit(),
            content_pin: thread.target.content_pin().cloned(),
            resolved_start_line: thread.resolved_start_line,
            state: thread.state,
            stale: thread.stale,
            channel: thread.channel,
            pending: thread.pending,
            whole_file: thread.target.is_whole_file(),
            batch_held: batch.held,
            allowed_transitions: thread.state.allowed_transitions(Channel::Human),
            text_html,
            folded_text,
            excerpt_spans,
            replies: replies.into_iter().map(RenderedReply::from_reply).collect(),
            history,
            follows,
            created_at: thread.created_at,
        }
    }
}

/// One highlighter reads every line, so a construct that spans lines keeps its colour.
fn excerpt_spans(thread: &Thread) -> Vec<Vec<MergedSpan>> {
    let Some(excerpt) = thread.cached_excerpt.as_deref() else {
        return Vec::new();
    };

    let (path, diff) = match &thread.target {
        Target::Diff { anchor, .. } => (
            Some(anchor.lines.file_path.as_str()),
            anchor.lines.source == Source::Diff,
        ),
        Target::CurrentFile { pin, .. } => (Some(pin.file_path.as_str()), false),
        Target::Commit(_) | Target::None => (None, false),
    };
    let mut highlighter = path.and_then(|path| syntax::FileName::of(path).highlighter());

    excerpt
        .split('\n')
        .map(|line| {
            let code = match line.strip_prefix(['+', '-', ' ']) {
                Some(code) if diff => code,
                _ => line,
            };
            let tokens = highlighter
                .as_mut()
                .map(|h| syntax::highlight_line_with(h, code))
                .unwrap_or_default();

            syntax::spans_of(code, &tokens, &[])
        })
        .collect()
}

impl RenderedReply {
    fn from_reply(reply: Reply) -> Self {
        let text_html = render_comment_text(&reply.text);
        Self {
            id: reply.id,
            text: reply.text,
            text_html,
            channel: reply.channel,
            created_at: reply.created_at,
            pending: reply.pending,
            seen: reply.seen,
        }
    }
}

#[cfg(test)]
mod tests;
