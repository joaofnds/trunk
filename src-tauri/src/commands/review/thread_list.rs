use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, replies, reviews, threads};

use super::repo_store::{blocking_store, prepare};
use super::snapshot_pins::sweep_once;
use crate::state::{RepoState, ReviewStoreState};

/// A stored reply plus its markdown body rendered to sanitized HTML, matching
/// `RenderedThread`'s `text_html` treatment.
#[derive(Debug, Serialize, Clone)]
pub struct RenderedReply {
    pub id: String,
    pub text: String,
    pub text_html: crate::markup::Markup,
    pub channel: trunk_review::types::Channel,
    pub created_at: i64,
    pub pending: bool,
    pub seen: bool,
}

impl RenderedReply {
    fn from_reply(r: replies::Reply) -> Self {
        let text_html = crate::commands::markdown::render_comment_text(&r.text);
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

/// A stored thread plus its markdown body rendered to sanitized HTML and its replies.
///
/// The persisted body stays raw source (the composer round-trips it); `text_html` is
/// derived at list time so the frontend can `{@html}` the body without a per-card
/// render IPC.
#[derive(Debug, Serialize, Clone)]
pub struct RenderedThread {
    pub id: String,
    pub review_id: String,
    pub text: String,
    pub anchor: Option<trunk_review::types::Anchor>,
    pub cached_excerpt: Option<String>,
    pub commit_oid: Option<String>,
    pub content_pin: Option<trunk_review::types::ContentPin>,
    /// Where the backend most recently found the pinned block. The frontend
    /// renders at this line and performs no occurrence search of its own, so
    /// the two sides cannot disagree about what an occurrence is.
    pub resolved_start_line: Option<u32>,
    pub state: trunk_review::types::ThreadState,
    pub stale: bool,
    pub channel: trunk_review::types::Channel,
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
    pub allowed_transitions: Vec<trunk_review::types::ThreadState>,
    pub text_html: crate::markup::Markup,
    /// Syntax spans for each line of `cached_excerpt`, over the line's code
    /// past the gutter a diff excerpt carries, in the UTF-16 offsets the card
    /// slices by. Empty when there is no excerpt.
    pub excerpt_spans: Vec<Vec<crate::types::MergedSpan>>,
    pub replies: Vec<RenderedReply>,
    /// Each state change the thread went through, oldest first, which the
    /// card draws among the replies by time.
    pub history: Vec<trunk_review::reviewdb::history::StateChange>,
    /// Each move onto the rewritten copy of the thread's commit, oldest first,
    /// which the card draws among the replies by time like a state change.
    pub follows: Vec<trunk_review::reviewdb::follow::Followed>,
    /// Wall-clock seconds when the root comment was submitted, which the card
    /// shows as an age beside the author, as each reply shows its own.
    pub created_at: i64,
}

/// Highlights a thread's saved excerpt line by line with one highlighter, so a
/// construct that spans lines keeps its colour. A diff excerpt's lines start
/// with the gutter character the card strips, so the spans start past it; a
/// current-file excerpt is the file's own lines. A language Trunk cannot
/// highlight gets one uncoloured span per line.
fn excerpt_spans(t: &threads::Thread) -> Vec<Vec<crate::types::MergedSpan>> {
    let Some(excerpt) = t.cached_excerpt.as_deref() else {
        return Vec::new();
    };
    let (path, diff) = match (&t.anchor, &t.content_pin) {
        (Some(anchor), _) => (
            Some(anchor.file_path.as_str()),
            anchor.source == trunk_review::types::Source::Diff,
        ),
        (None, Some(pin)) => (Some(pin.file_path.as_str()), false),
        (None, None) => (None, false),
    };
    let mut highlighter =
        path.and_then(|p| crate::syntax::create_highlighter(crate::syntax::extension_from_path(p)));
    excerpt
        .split('\n')
        .map(|line| {
            let code = match line.strip_prefix(['+', '-', ' ']) {
                Some(code) if diff => code,
                _ => line,
            };
            let tokens = highlighter
                .as_mut()
                .map(|h| crate::syntax::highlight_line_with(h, code))
                .unwrap_or_default();
            let len = u32::try_from(code.len()).unwrap_or(u32::MAX);
            let mut spans = crate::syntax::merge_spans(&tokens, &[], len);
            crate::syntax::merged_spans_to_utf16(&mut spans, code);
            spans
        })
        .collect()
}

impl RenderedThread {
    fn from_thread(
        t: threads::Thread,
        replies: Vec<replies::Reply>,
        history: Vec<trunk_review::reviewdb::history::StateChange>,
        follows: Vec<trunk_review::reviewdb::follow::Followed>,
        batch_held: bool,
    ) -> Self {
        let text_html = crate::commands::markdown::render_comment_text(&t.text);
        let excerpt_spans = excerpt_spans(&t);
        Self {
            id: t.id,
            review_id: t.review_id,
            text: t.text,
            anchor: t.anchor,
            cached_excerpt: t.cached_excerpt,
            commit_oid: t.commit_oid,
            content_pin: t.content_pin,
            resolved_start_line: t.resolved_start_line,
            state: t.state,
            stale: t.stale,
            channel: t.channel,
            pending: t.pending,
            whole_file: t.whole_file,
            batch_held,
            allowed_transitions: t
                .state
                .allowed_transitions(trunk_review::types::Channel::Human),
            text_html,
            excerpt_spans,
            replies: replies.into_iter().map(RenderedReply::from_reply).collect(),
            history,
            follows,
            created_at: t.created_at,
        }
    }
}

/// The threads of the review `review_id` names, else of the repo's active one,
/// each with its replies.
///
/// A repo with no active review has no threads to show — an empty list, not an error:
/// there is no "session is active" concept left to report.
///
/// # Errors
///
/// Returns whatever the store returns when the read fails.
pub fn list_threads_inner(
    store: &Store,
    canonical: &Path,
    review_id: Option<&str>,
) -> Result<Vec<RenderedThread>, TrunkError> {
    store.read(|conn| {
        let Some(review_id) = reviews::requested_or_active(conn, canonical, review_id)? else {
            return Ok(vec![]);
        };
        let listed =
            threads::list_with_replies(conn, &review_id, trunk_review::types::Channel::Human)?;
        let ids: Vec<String> = listed.iter().map(|(t, _)| t.id.clone()).collect();
        let mut histories = trunk_review::reviewdb::history::list_for_threads(conn, &ids)?;
        let mut follows = trunk_review::reviewdb::follow::list_for_threads(conn, &ids)?;
        let batch_held = reviews::holds_batch(conn, &review_id)?;

        Ok(listed
            .into_iter()
            .map(|(t, replies)| {
                let history = histories.remove(&t.id).unwrap_or_default();
                let followed = follows.remove(&t.id).unwrap_or_default();
                RenderedThread::from_thread(t, replies, history, followed, batch_held)
            })
            .collect())
    })
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn list_threads<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    swept: State<'_, crate::state::SweptRepos>,
    app: AppHandle<R>,
) -> Result<Vec<RenderedThread>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let swept_repos = swept.inner().clone_handle();
    let target = canonical.clone();
    blocking_store(&activity, move || {
        sweep_once(&store, &target, &path, &swept_repos);
        list_threads_inner(&store, &target, review_id.as_deref())
    })
    .await
}
