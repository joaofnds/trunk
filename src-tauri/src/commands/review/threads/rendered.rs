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

use crate::commands::markdown::render_comment_text;
use crate::markup::Markup;
use crate::syntax::{self, MergedSpan};

/// A stored thread plus its markdown body rendered to sanitized HTML and its replies.
///
/// The persisted body stays raw source (the composer round-trips it); `text_html` is
/// derived at list time so the frontend can `{@html}` the body without a per-card
/// render IPC.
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
    /// Where the backend most recently found the pinned block. The frontend
    /// renders at this line and performs no occurrence search of its own, so
    /// the two sides cannot disagree about what an occurrence is.
    pub resolved_start_line: Option<u32>,
    pub state: ThreadState,
    pub stale: bool,
    pub channel: Channel,
    /// Held in the review's batch: the agent cannot read it until the user
    /// sends the batch.
    pub pending: bool,
    /// About the whole file rather than the lines its anchor spans.
    pub whole_file: bool,
    /// Whether the thread's review holds a batch, which every comment the user
    /// adds to it joins until they send it, so the card offers no way to send
    /// a reply alone.
    pub batch_held: bool,
    // The states a UI gesture may legally move this thread to, in the order
    // the card presents them — `ThreadState::allowed_transitions` for
    // `Channel::Human`, precomputed here so the card never re-derives the
    // matrix. The CLI claims `Channel::Agent` and computes its own set.
    pub allowed_transitions: Vec<ThreadState>,
    pub text_html: Markup,
    /// Syntax spans for each line of `cached_excerpt`, over the line's code
    /// past the gutter a diff excerpt carries, in the UTF-16 offsets the card
    /// slices by. Empty when there is no excerpt.
    pub excerpt_spans: Vec<Vec<MergedSpan>>,
    pub replies: Vec<RenderedReply>,
    /// Each state change the thread went through, oldest first, which the
    /// card draws among the replies by time.
    pub history: Vec<StateChange>,
    /// Each move onto the rewritten copy of the thread's commit, oldest first,
    /// which the card draws among the replies by time like a state change.
    pub follows: Vec<Followed>,
    /// Wall-clock seconds when the root comment was submitted, which the card
    /// shows as an age beside the author, as each reply shows its own.
    pub created_at: i64,
}

/// A stored reply plus its markdown body rendered to sanitized HTML, matching
/// `RenderedThread`'s `text_html` treatment.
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

impl RenderedThread {
    /// `stored`, in a review that holds a batch or not.
    #[must_use]
    pub fn of(stored: StoredThread, batch_held: bool) -> Self {
        let StoredThread {
            thread: t,
            replies,
            history,
            follows,
        } = stored;
        let text_html = render_comment_text(&t.text);
        let excerpt_spans = excerpt_spans(&t);
        Self {
            id: t.id,
            review_id: t.review_id,
            text: t.text,
            anchor: t.target.anchor().cloned(),
            cached_excerpt: t.cached_excerpt,
            commit_oid: t.target.noted_commit(),
            content_pin: t.target.content_pin().cloned(),
            resolved_start_line: t.resolved_start_line,
            state: t.state,
            stale: t.stale,
            channel: t.channel,
            pending: t.pending,
            whole_file: t.target.is_whole_file(),
            batch_held,
            allowed_transitions: t.state.allowed_transitions(Channel::Human),
            text_html,
            excerpt_spans,
            replies: replies.into_iter().map(RenderedReply::from_reply).collect(),
            history,
            follows,
            created_at: t.created_at,
        }
    }
}

/// Highlights a thread's saved excerpt line by line with one highlighter, so a
/// construct that spans lines keeps its colour. A diff excerpt's lines start
/// with the gutter character the card strips, so the spans start past it; a
/// current-file excerpt is the file's own lines. A language Trunk cannot
/// highlight gets one uncoloured span per line.
fn excerpt_spans(t: &Thread) -> Vec<Vec<MergedSpan>> {
    let Some(excerpt) = t.cached_excerpt.as_deref() else {
        return Vec::new();
    };
    let (path, diff) = match &t.target {
        Target::Diff { anchor, .. } => (
            Some(anchor.lines.file_path.as_str()),
            anchor.lines.source == Source::Diff,
        ),
        Target::CurrentFile { pin, .. } => (Some(pin.file_path.as_str()), false),
        Target::Commit(_) | Target::None => (None, false),
    };
    let mut highlighter = path.and_then(|path| syntax::Extension::of(path).highlighter());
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
            let len = u32::try_from(code.len()).unwrap_or(u32::MAX);
            let mut spans = syntax::merge_spans(&tokens, &[], len);
            syntax::merged_spans_to_utf16(&mut spans, code);
            spans
        })
        .collect()
}

impl RenderedReply {
    fn from_reply(r: Reply) -> Self {
        let text_html = render_comment_text(&r.text);
        Self {
            id: r.id,
            text: r.text,
            text_html,
            channel: r.channel,
            created_at: r.created_at,
            pending: r.pending,
            seen: r.seen,
        }
    }
}
