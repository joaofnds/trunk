//! Review commands over the persistent store.
//!
//! Thin `#[tauri::command]`s over testable `_inner(store: &Store, ...)`
//! functions. `resolve_data_dir` needs an `AppHandle`, which exists only in this
//! layer; everything under `reviewdb` takes `&Path` / `&Store`, which is the
//! wedge tests use and what milestone 3's CLI needs.
//!
//! Canonical-path keying: the repo's `PathBuf` is canonicalized so a repo opened
//! via a symlink or alias reaches the same reviews.

use crate::state::{CommitCache, OpenRepos, RepoState, ReviewStoreState};
use reviews::Review;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};
use trunk_git::blob_reader::WorkingTreeFile;
use trunk_git::commit::summary;
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;
use trunk_review::range::{compute_range_oids, review_commits, validate_range};
use trunk_review::resolution::{CommentResolution, resolve_all};
use trunk_review::reviewdb::{
    Store, commits, drafts, minted, pins, replies, reviews, snapshots, threads,
};
use trunk_review::types::SessionCommit;

/// Look the repo up in `RepoState`'s map and canonicalize its `PathBuf`.
/// Returns `not_open` when the path is not a currently-open repo.
fn canonical_of(path: &str, state_map: &OpenRepos) -> Result<PathBuf, TrunkError> {
    let path_buf = state_map.path_for(path)?;
    std::fs::canonicalize(path_buf).map_err(|e| TrunkError::new("io", e.to_string()))
}

/// The review store for this app, opening it on first use.
fn open_cached(
    slot: &Mutex<Option<Arc<Store>>>,
    data_dir: &Path,
) -> Result<Arc<Store>, TrunkError> {
    // The lock is held across the open on purpose: releasing it to open and
    // re-taking it to store would let two callers each open the store, and the
    // loser's handle would be dropped after it had already been handed out.
    let mut slot = slot.lock().unwrap();
    let store = match slot.as_ref() {
        Some(store) => Arc::clone(store),
        None => Arc::clone(slot.insert(Arc::new(trunk_review::reviewdb::open(data_dir)?))),
    };
    drop(slot);

    Ok(store)
}

/// Emit `reviews-changed` for `canonical`, logging on failure. The payload is
/// the canonical repo path, so the frontend's filter shape is unchanged. Failure
/// here is an unrecoverable runtime fault (dead event bus); the diagnostic goes
/// to stderr because the codebase has no `log` dependency.
fn emit_reviews_changed<R: Runtime>(app: &AppHandle<R>, canonical: &Path) {
    if let Err(e) = app.emit("reviews-changed", canonical.to_string_lossy().into_owned()) {
        eprintln!(
            "reviews-changed emit failed for {}: {}",
            canonical.display(),
            e
        );
    }
}

/// Run store work off the async runtime. A contended SQLite write waits up to
/// `busy_timeout`, which would otherwise pin a tokio worker for five seconds —
/// the same reason the git2 paths already use `spawn_blocking`.
pub(crate) async fn blocking_store<T: Send + 'static>(
    activity: &crate::activity::Activity,
    f: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    activity
        .spawn_blocking(f)
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())
}

/// Run `f` on the blocking pool, then emit `reviews-changed` for `canonical`.
/// Every review command that mutates the store ends this way, so a command
/// cannot mutate and forget the emit.
async fn write_and_notify<R: Runtime, T: Send + 'static>(
    activity: &crate::activity::Activity,
    app: &AppHandle<R>,
    canonical: &Path,
    f: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, String> {
    let v = blocking_store(activity, f).await?;
    emit_reviews_changed(app, canonical);
    Ok(v)
}

/// Resolve `path` and open the store. Every command below starts this way.
async fn prepare<R: Runtime>(
    activity: &crate::activity::Activity,
    path: &str,
    state: &RepoState,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
) -> Result<(PathBuf, Arc<Store>), String> {
    let state_map = state.snapshot();
    let raw = path.to_string();
    let canonical = blocking_store(activity, move || canonical_of(&raw, &state_map)).await?;

    Ok((canonical, open_store(activity, store, app).await?))
}

/// How the review store knows commit `oid` in the repository at `path`: as a
/// snapshot Trunk minted, as a commit named before mints were recorded, or not.
pub(crate) async fn provenance<R: Runtime>(
    activity: &crate::activity::Activity,
    path: &str,
    state: &RepoState,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
    oid: git2::Oid,
) -> Result<minted::Provenance, String> {
    let (canonical, store) = prepare(activity, path, state, store, app).await?;

    blocking_store(activity, move || {
        store.read(|conn| minted::provenance_of(conn, &canonical, &oid.to_string()))
    })
    .await
}

/// The review store, opened off the async runtime: opening does
/// `create_dir_all`, four pragmas and the migration ladder, and can wait on
/// another process's write lock, for the reason `blocking_store` documents.
async fn open_store<R: Runtime>(
    activity: &crate::activity::Activity,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
) -> Result<Arc<Store>, String> {
    let slot = store.0.clone_handle();
    let app_dir = super::store_data_dir(app)?;

    blocking_store(activity, move || open_cached(&slot, &app_dir)).await
}

/// Reclaim this repo's abandoned snapshot pins, once per process.
///
/// The first review command to touch a repo is this process's "app start" for
/// it: the store opens lazily and per repo. Nothing panel-visible changes, so
/// this emits nothing. A sweep failure is not the caller's failure — the
/// command it rode in on has nothing to do with pins — so it is reported to
/// stderr and swallowed.
pub fn sweep_once(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    swept: &crate::state::SweptRepos,
) {
    if !swept.claim(canonical) {
        return;
    }

    let now = trunk_review::reviewdb::now_secs();
    report_sweep(
        sweep_unanchored_pins(store, canonical, repo_path, now),
        canonical,
    );
}

/// Reclaiming pins is housekeeping: it is never the purpose of the command it
/// rides on, and the caller's own work has already committed by the time it
/// runs. A failure goes to stderr so the command still reports what it did.
fn report_sweep(result: Result<usize, TrunkError>, canonical: &Path) {
    if let Err(e) = result {
        eprintln!(
            "snapshot pin sweep failed for {}: {}",
            canonical.display(),
            e.message
        );
    }
}

// ── Threads ──────────────────────────────────────────────────────────────────

/// Everything a submitted thread carries. `anchor` is the diff-anchored shape
/// and `commit_oid` the commit-level note; exactly one is set, matching the two
/// comment shapes the app writes today.
#[derive(Debug)]
pub struct SubmitThreadRequest {
    pub text: String,
    pub anchor: Option<trunk_review::types::Anchor>,
    pub commit_oid: Option<String>,
    /// A current-file thread's target. Carries no commit oid, so a thread that
    /// has one is never a current-file thread and vice versa.
    pub content_pin: Option<trunk_review::types::ContentPin>,
    pub cached_excerpt: Option<String>,
    /// True for the diff composer's submit, which owns the draft row. A
    /// commit-level note is independent of the composer and must leave a
    /// half-typed line comment alone.
    pub clears_draft: bool,
    pub delivery: trunk_review::types::Delivery,
    /// About the whole file the anchor or pin spans rather than those lines.
    pub whole_file: bool,
}

/// Submit a thread into the repo's active review, creating one when there is
/// none.
///
/// One transaction covers all three writes — create the review, insert the
/// thread, clear the draft — so a submit either lands whole or not at all. A
/// partial commit would strand a review with no thread, which is a review the
/// user can neither send nor explain.
///
/// # Errors
///
/// Returns whatever the store returns when the transaction fails. Nothing is
/// written on the error path.
pub fn submit_thread_inner(
    store: &Store,
    canonical: &Path,
    req: SubmitThreadRequest,
    now: i64,
) -> Result<String, TrunkError> {
    submit_thread_into(store, canonical, None, req, now)
}

/// `submit_thread_inner` with the repo available, so a thread landing against a
/// snapshot whose pin was already reclaimed can restore it.
///
/// That happens when a submit outlives `IN_FLIGHT_GRACE_SECS` — a machine asleep with
/// the composer open. Without this the thread lands on a commit gc will collect,
/// silently, which is the loss this design exists to prevent.
///
/// # Errors
///
/// Returns whatever the store returns when the transaction fails. A failure to
/// re-pin afterwards is not an error: the thread has already committed.
pub fn submit_thread_into(
    store: &Store,
    canonical: &Path,
    repo: Option<&git2::Repository>,
    req: SubmitThreadRequest,
    now: i64,
) -> Result<String, TrunkError> {
    let (thread_id, restored) = submit_thread_write(store, canonical, req, now)?;

    // The thread has committed. Re-pinning is a repair on top of it, so its
    // failure is never this submit's failure: the comment exists either way,
    // and an error here would tell the user their comment was lost and invite
    // them to send it twice. The commit may even be gone already, in which case
    // there is nothing to re-pin and the thread renders from its stored
    // excerpt, which is what a superseded anchor has always done.
    if let (Some(repo), Some(oid)) = (repo, restored) {
        repin_restored(repo, &oid, canonical);
    }

    Ok(thread_id)
}

/// Put back the keepalive ref for a snapshot the sweep reclaimed under an
/// in-flight submit. Reports rather than propagates: see `submit_thread_into`.
/// The store half has already checked that Trunk minted the oid.
fn repin_restored(repo: &git2::Repository, oid: &str, canonical: &Path) {
    let parsed = match git2::Oid::from_str(oid) {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("re-pin skipped for {} in {}: {e}", oid, canonical.display());
            return;
        }
    };

    if let Err(e) = repo.find_commit(parsed) {
        eprintln!(
            "re-pin found nothing to pin for {} in {}: {}",
            oid,
            canonical.display(),
            e.message()
        );
        return;
    }

    if let Err(e) = trunk_review::snapshot::keep_snapshot_ref(repo, parsed) {
        eprintln!(
            "re-pin failed for {} in {}: {}",
            oid,
            canonical.display(),
            e.message
        );
    }
}

/// The store half of a submit. Returns the thread id, and the anchor oid when
/// it named a snapshot whose pin had already been reclaimed.
///
/// `mark_anchored` reports `Restored` for a real commit too, since a real commit
/// has no `snapshot_pins` row either. Only Trunk's mint record separates the
/// two, so a commit that merely claims the snapshot author takes no pin.
fn submit_thread_write(
    store: &Store,
    canonical: &Path,
    req: SubmitThreadRequest,
    now: i64,
) -> Result<(String, Option<String>), TrunkError> {
    store.write(|tx| {
        let review_id = reviews::ensure_active(tx, canonical, now)?;
        let anchor_oid = req
            .anchor
            .as_ref()
            .map(|a| a.commit_oid.clone())
            .or_else(|| req.commit_oid.clone());
        let thread_id = threads::insert(
            tx,
            &review_id,
            threads::NewThread {
                text: req.text,
                anchor: req.anchor,
                commit_oid: req.commit_oid,
                content_pin: req.content_pin,
                cached_excerpt: req.cached_excerpt,
                delivery: req.delivery,
                whole_file: req.whole_file,
            },
            now,
        )?;
        // Same transaction as the thread: a pin can never be reclaimed between
        // the thread landing and its snapshot being marked as used.
        let restored = match anchor_oid {
            Some(oid)
                if pins::mark_anchored(tx, canonical, &oid, now)? == pins::Anchored::Restored
                    && minted::was_minted(tx, canonical, &oid)? =>
            {
                Some(oid)
            }
            _ => None,
        };
        if req.clears_draft {
            drafts::delete(tx, canonical)?;
        }

        Ok((thread_id, restored))
    })
}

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
pub async fn add_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    text: String,
    anchor: trunk_review::types::Anchor,
    cached_excerpt: String,
    delivery: trunk_review::types::Delivery,
    whole_file: bool,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let req = SubmitThreadRequest {
        text,
        anchor: Some(anchor),
        commit_oid: None,
        content_pin: None,
        cached_excerpt: Some(cached_excerpt),
        clears_draft: true,
        delivery,
        whole_file,
    };
    let target = canonical.clone();
    let now = trunk_review::reviewdb::now_secs();
    write_and_notify(&activity, &app, &canonical, move || {
        let repo = git2::Repository::open(&path).ok();
        submit_thread_into(&store, &target, repo.as_ref(), req, now)
    })
    .await?;

    Ok(())
}

/// Submit a thread pinned to a line range of a tracked file's current content.
///
/// The block is read from the file here rather than taken from the caller: the
/// pin and the file must agree about what was selected, and only one of them
/// holds the bytes. The ordinal is which occurrence of that block the selected
/// range is, so the thread renders against the lines the user picked rather
/// than against the file's first identical twin.
///
/// A whole-file thread pins the file as it reads here and ignores the range,
/// which is as old as the composer: a file that grew while the comment was
/// written would otherwise be pinned short and read stale at once.
///
/// Nothing is written into the repository. That is the whole reason a
/// current-file comment pins content instead of minting a snapshot commit.
///
/// # Errors
///
/// Returns `not_found` when the file will not read at the working tree, is
/// binary by the rule the current-file view applies, or is not UTF-8 (which the
/// view decodes lossily and this path does not), `invalid_range` when the range
/// names lines the file does not have, and whatever the store returns when the
/// write fails.
pub fn submit_current_file_thread_inner(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    file_path: &str,
    start_line: u32,
    end_line: u32,
    text: &str,
    delivery: trunk_review::types::Delivery,
    whole_file: bool,
    now: i64,
) -> Result<String, TrunkError> {
    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;
    let not_text = || TrunkError::new("not_found", format!("{file_path} is not text"));
    let text_of_file =
        match trunk_git::blob_reader::read_tracked_working_tree_file(&repo, file_path)? {
            WorkingTreeFile::Binary { .. } => return Err(not_text()),
            WorkingTreeFile::Text(bytes) => String::from_utf8(bytes).map_err(|_| not_text())?,
        };

    let pin = if whole_file {
        trunk_review::reviewdb::stale::pin_whole_file(&text_of_file, file_path)
    } else {
        trunk_review::reviewdb::stale::pin_range(&text_of_file, file_path, start_line, end_line)?
    };

    let req = SubmitThreadRequest {
        text: text.to_string(),
        anchor: None,
        commit_oid: None,
        cached_excerpt: (!whole_file).then(|| pin.block.clone()),
        content_pin: Some(pin),
        clears_draft: true,
        delivery,
        whole_file,
    };

    submit_thread_inner(store, canonical, req, now)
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
pub async fn add_current_file_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    file_path: String,
    start_line: u32,
    end_line: u32,
    text: String,
    delivery: trunk_review::types::Delivery,
    whole_file: bool,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let now = trunk_review::reviewdb::now_secs();
    write_and_notify(&activity, &app, &canonical, move || {
        submit_current_file_thread_inner(
            &store, &target, &path, &file_path, start_line, end_line, &text, delivery, whole_file,
            now,
        )
        .map(|_| ())
    })
    .await?;

    Ok(())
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
pub async fn add_commit_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    commit_oid: String,
    text: String,
    delivery: trunk_review::types::Delivery,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let req = SubmitThreadRequest {
        text,
        anchor: None,
        commit_oid: Some(commit_oid),
        content_pin: None,
        cached_excerpt: None,
        clears_draft: false,
        delivery,
        whole_file: false,
    };
    let target = canonical.clone();
    let now = trunk_review::reviewdb::now_secs();
    write_and_notify(&activity, &app, &canonical, move || {
        let repo = git2::Repository::open(&path).ok();
        submit_thread_into(&store, &target, repo.as_ref(), req, now)
    })
    .await?;

    Ok(())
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
pub async fn edit_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    text: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| threads::edit(tx, &target, &id, &text, now))
    })
    .await?;

    Ok(())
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
pub async fn delete_thread<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        store.write(|tx| threads::delete(tx, &target, &id))
    })
    .await?;

    Ok(())
}

/// Add a human-attributed reply to a thread. A UI write always records
/// `Channel::Human` — the CLI is the only writer that may ever record
/// `Channel::Agent` (spec §2).
///
/// # Errors
///
/// Returns `not_found` when `thread_id` names no thread in this repo, and
/// whatever the store returns when the write fails.
pub fn add_reply_inner(
    store: &Store,
    repo_path: &Path,
    thread_id: &str,
    text: &str,
    delivery: trunk_review::types::Delivery,
    now: i64,
) -> Result<String, TrunkError> {
    store.write(|tx| {
        replies::add(
            tx,
            repo_path,
            thread_id,
            text,
            trunk_review::types::Channel::Human,
            delivery,
            now,
        )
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
pub async fn add_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    thread_id: String,
    text: String,
    delivery: trunk_review::types::Delivery,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        add_reply_inner(&store, &target, &thread_id, &text, delivery, now)
    })
    .await?;

    Ok(())
}

/// Edit a reply's text.
///
/// No `_inner` seam here, unlike `add_reply_inner`/`set_thread_state_inner`:
/// those hardcode `Channel::Human` (a command-layer rule worth testing on its
/// own), while this command adds no logic beyond the write — `replies::edit`
/// already does the full refusal check and is exercised directly in
/// `test_reviewdb.rs`.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn edit_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    text: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| replies::edit(tx, &target, &id, &text, now))
    })
    .await?;

    Ok(())
}

/// No `_inner` seam here either, for the same reason as `edit_reply`:
/// `replies::delete` carries the whole refusal check and is tested directly.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn delete_reply<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        store.write(|tx| replies::delete(tx, &target, &id))
    })
    .await?;

    Ok(())
}

/// Move a thread's state from a UI gesture — always `Channel::Human`; the CLI
/// is the only caller that may claim `Channel::Agent` (spec §2).
///
/// # Errors
///
/// Returns `not_found` when `id` names no thread in this repo,
/// `illegal_transition` when a human may not make that move, and whatever the
/// store returns when the write fails.
pub fn set_thread_state_inner(
    store: &Store,
    canonical: &Path,
    id: &str,
    next: trunk_review::types::ThreadState,
    now: i64,
) -> Result<(), TrunkError> {
    store.write(|tx| {
        threads::set_state(
            tx,
            canonical,
            id,
            next,
            trunk_review::types::Channel::Human,
            now,
        )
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
pub async fn set_thread_state<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    id: String,
    next: trunk_review::types::ThreadState,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        set_thread_state_inner(&store, &target, &id, next, now)
    })
    .await?;

    Ok(())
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

/// Recompute this repo's thread staleness, announcing the result only when a
/// thread's value actually moved.
///
/// The frontend calls this once when it starts showing a repository, and from
/// its own `repo-changed` handler after that. Nothing on the
/// Rust side consumes that event, and the two existing seams are both wrong for
/// it: `list_threads` is never reached by a filesystem change, and `sweep_once`
/// runs at most once per process, so a recompute built to its shape would
/// freeze the flag at whatever it was when the app started.
///
/// A thread may name a commit that left the graph without the graph changing,
/// such as an unsent draft submitted on it, so the pass follows rewritten
/// commits first, against the graph published now.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn refresh_thread_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<usize, String> {
    follow_then_recompute(
        &activity,
        path,
        &state,
        &store,
        &app,
        recompute_staleness,
        true,
    )
    .await
}

/// Follow rewritten commits against the graph published now, then run
/// `recompute`, announcing a follow that moved anything, and the recompute's
/// changes when `announce_changes` asks for it.
///
/// A follow failure is not the recheck's failure, since the stale markers do
/// not depend on it, so it is reported to stderr and the recompute still runs.
/// A follow that committed is announced even when the recompute then fails.
async fn follow_then_recompute<R: Runtime>(
    activity: &crate::activity::Activity,
    path: String,
    state: &RepoState,
    store: &ReviewStoreState,
    app: &AppHandle<R>,
    recompute: fn(&Store, &Path, &str) -> Result<usize, TrunkError>,
    announce_changes: bool,
) -> Result<usize, String> {
    let (canonical, store) = prepare(activity, &path, state, store, app).await?;

    let target = canonical.clone();
    let handle = app.clone();
    let (followed, changed) = blocking_store(activity, move || {
        let cache = handle.state::<CommitCache>();
        let published = cache.snapshot(&path);
        let followed = follow_rewritten_commits(&store, &target, &path, published.as_ref(), &cache)
            .unwrap_or_else(|error| {
                eprintln!("following rewritten commits failed: {}", error.message);
                0
            });
        Ok((followed, recompute(&store, &target, &path)))
    })
    .await?;
    let marked = matches!(changed, Ok(count) if count > 0);
    if followed > 0 || (announce_changes && marked) {
        emit_reviews_changed(app, &canonical);
    }

    changed.map_err(|error| error.to_json())
}

/// Move threads off the commits a rewrite replaced, onto their copies.
///
/// The copies come from the history `published` captured. Nothing moves before
/// a graph is published, since only a capture says which commits left it, and
/// nothing moves once `cache` holds a newer history than `published`, checked
/// inside the store write: a follow decided on an older capture would take a
/// thread off a copy a newer follow moved it to, back onto the commit the
/// rewrite replaced.
///
/// # Errors
///
/// Returns the git error when the repository will not open or a commit will
/// not read, and the store error when the write fails.
pub fn follow_rewritten_commits(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    published: Option<&trunk_git::graph_input::GraphSnapshot>,
    cache: &CommitCache,
) -> Result<usize, TrunkError> {
    let Some(published) = published else {
        return Ok(0);
    };

    let repo = git2::Repository::open(repo_path)?;
    trunk_review::reviewdb::follow::follow_while(
        store,
        canonical,
        &repo,
        published.captured_commits(),
        trunk_review::reviewdb::now_secs(),
        || {
            cache
                .snapshot(repo_path)
                .is_some_and(|now| now.same_history_as(published))
        },
    )
}

/// Run the follow step whenever a graph publication replaces a repository's
/// history, so a rebase run in a terminal moves its threads as soon as Trunk
/// sees the rewritten graph, with no later event needed.
///
/// # Panics
///
/// Panics when the commit cache's observer lock is poisoned.
pub fn follow_on_publication<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let observer: crate::state::PublicationObserver = Arc::new(move |path, published| {
        let handle = handle.clone();
        let path = path.to_owned();
        let published = published.clone();
        let Ok(activity) = crate::activity::Activity::for_app(&handle) else {
            return;
        };
        tauri::async_runtime::spawn(async move {
            if let Err(error) = follow_published(&activity, &handle, path, published).await {
                eprintln!("following rewritten commits failed: {error}");
            }
        });
    });

    app.state::<CommitCache>().observe_publications(observer);
}

/// Follow against `published`, resolving `path` on disk rather than through the
/// open set: opening a repository publishes its first graph before registering
/// it, and that first graph is the one that sees a rewrite made while Trunk was
/// closed.
async fn follow_published<R: Runtime>(
    activity: &crate::activity::Activity,
    app: &AppHandle<R>,
    path: String,
    published: trunk_git::graph_input::GraphSnapshot,
) -> Result<(), String> {
    let raw = path.clone();
    let canonical = blocking_store(activity, move || {
        std::fs::canonicalize(&raw).map_err(|e| TrunkError::new("io", e.to_string()))
    })
    .await?;
    let store = open_store(activity, &app.state::<ReviewStoreState>(), app).await?;

    let target = canonical.clone();
    let handle = app.clone();
    let followed = blocking_store(activity, move || {
        let cache = handle.state::<CommitCache>();
        follow_rewritten_commits(&store, &target, &path, Some(&published), &cache)
    })
    .await?;
    if followed > 0 {
        emit_reviews_changed(app, &canonical);
    }

    Ok(())
}

/// Record that the review panel showed the user these agent replies.
///
/// It announces the change only when one of them was unseen, so a panel
/// reporting the same replies again does not refresh every view of the
/// repository.
///
/// # Errors
///
/// Returns the store error as JSON, or `spawn_error` when the blocking task
/// cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn mark_replies_seen<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    ids: Vec<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<usize, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let changed = blocking_store(&activity, move || {
        store.write_if(
            |tx| replies::mark_seen(tx, &target, &ids),
            |changed| *changed > 0,
        )
    })
    .await?;
    if changed > 0 {
        emit_reviews_changed(&app, &canonical);
    }

    Ok(changed)
}

/// Refresh real commit availability after a refs-only event. The requesting view
/// reads the result directly, avoiding a broad review event and file resolution.
///
/// Rewritten commits are followed first, as in `refresh_thread_staleness`, and
/// a follow is announced, since it moves threads the view has not asked about.
///
/// # Errors
/// Returns a store, repository or blocking-task error as JSON.
#[tauri::command]
pub async fn refresh_thread_ref_staleness<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<usize, String> {
    follow_then_recompute(
        &activity,
        path,
        &state,
        &store,
        &app,
        recompute_ref_staleness,
        false,
    )
    .await
}

/// Resolve only commit anchors after a refs-only event; retain file-pin results.
/// # Errors
/// Returns a store, repository or blocking-task error as JSON.
#[tauri::command]
pub async fn resolve_thread_refs<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Vec<CommentResolution>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;
    blocking_store(&activity, move || {
        resolve_thread_refs_inner(&store, &canonical, &path, review_id.as_deref())
    })
    .await
}

// ── Reviews ──────────────────────────────────────────────────────────────────

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn list_reviews<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Vec<Review>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        store.read(|conn| reviews::list(conn, &canonical))
    })
    .await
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
pub async fn create_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    title: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<String, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let id = write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| {
            let id = reviews::create(tx, &target, title.as_deref(), now)?;
            reviews::set_active(tx, &target, &id)?;
            Ok(id)
        })
    })
    .await?;

    Ok(id)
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
pub async fn get_active_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Option<String>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        store.read(|conn| reviews::active(conn, &canonical))
    })
    .await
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
pub async fn set_active_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        set_active_review_inner(&store, &target, &review_id)
    })
    .await?;

    Ok(())
}

/// Point the repo's new comments at `review_id`, the seam the app's Make
/// active goes through.
///
/// # Errors
///
/// Returns `not_found` when `review_id` belongs to another repo or to none,
/// `archived` when the review is archived, and whatever the store returns
/// when the write fails.
pub fn set_active_review_inner(
    store: &Store,
    canonical: &Path,
    review_id: &str,
) -> Result<(), TrunkError> {
    store.write(|tx| reviews::set_active_checked(tx, canonical, review_id))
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
pub async fn rename_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    title: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| reviews::rename(tx, &target, &review_id, &title, now))
    })
    .await?;

    Ok(())
}

/// Archiving puts a review away from the list and the agent, never deletes it.
///
/// Nothing is removed and the snapshot keepalive refs stay. Archiving the active
/// review clears the pointer, so the next comment opens a fresh review.
///
/// Pruning superseded refs is milestone 2's, deliberately paired with the renderer's
/// excerpt-source flip.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn archive_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| reviews::archive(tx, &target, &review_id, now))
    })
    .await?;

    Ok(())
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
pub async fn unarchive_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| reviews::unarchive(tx, &target, &review_id, now))
    })
    .await?;

    Ok(())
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
pub async fn send_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| reviews::send_batch(tx, &target, &review_id, now))
    })
    .await?;

    Ok(())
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
pub async fn delete_review<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let repo_path = path.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        store.write(|tx| reviews::delete(tx, &target, &review_id))?;
        // Deleting a review is when a batch of pins becomes garbage: the
        // threads that anchored them go with it. The deletion has already
        // committed, so a failure here is not this command's failure — the
        // review is gone either way, and reporting an error would tell the
        // user a delete that happened did not.
        let now = trunk_review::reviewdb::now_secs();
        report_sweep(
            sweep_unanchored_pins(&store, &target, &repo_path, now),
            &target,
        );
        Ok(())
    })
    .await?;

    Ok(())
}

// ── Drafts ───────────────────────────────────────────────────────────────────

/// Write the per-repo draft row. Emits nothing: drafts are not panel-visible and
/// a per-keystroke emit would cause reload storms — today's deliberate silence,
/// kept.
///
/// # Errors
///
/// Returns whatever the store returns when the write fails.
pub fn save_draft_inner(
    store: &Store,
    canonical: &Path,
    text: &str,
    anchor: Option<&trunk_review::types::Anchor>,
    whole_file: bool,
    now: i64,
) -> Result<(), TrunkError> {
    // Quiet on purpose: a per-keystroke bump would make the poll refetch
    // every thread while the user types (plan §3).
    store.write_quiet(|tx| drafts::save(tx, canonical, text, anchor, whole_file, now))
}

/// The repo's draft, or `None` when it has none.
///
/// # Errors
///
/// Returns whatever the store returns when the read fails.
pub fn get_draft_inner(
    store: &Store,
    canonical: &Path,
) -> Result<Option<drafts::Draft>, TrunkError> {
    store.read(|conn| drafts::get(conn, canonical))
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
pub async fn save_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    text: String,
    anchor: Option<trunk_review::types::Anchor>,
    whole_file: bool,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        let now = trunk_review::reviewdb::now_secs();
        save_draft_inner(&store, &canonical, &text, anchor.as_ref(), whole_file, now)
    })
    .await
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
pub async fn delete_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        store.write(|tx| drafts::delete(tx, &canonical))
    })
    .await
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
pub async fn get_draft<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Option<drafts::Draft>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || get_draft_inner(&store, &canonical)).await
}

// ── The active review's commit set ───────────────────────────────────────────

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn seed_review_range<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    base_oid: String,
    tip_oid: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
        let base = git2::Oid::from_str(&base_oid).map_err(TrunkError::from)?;
        let tip = git2::Oid::from_str(&tip_oid).map_err(TrunkError::from)?;
        validate_range(&repo, base, tip)?;
        let range_oids = compute_range_oids(&repo, base, tip)?;

        // One transaction: creating the review and seeding it are one gesture, and
        // a failure between them would strand an empty active review the user can
        // neither send nor explain.
        let now = trunk_review::reviewdb::now_secs();
        // A range walks real history, so subjects are plain summaries — no
        // snapshot can appear in it.
        let members: Vec<commits::ReviewCommit> = range_oids
            .iter()
            .map(|oid| commits::ReviewCommit {
                oid: oid.clone(),
                subject: commit_summary(&repo, oid),
            })
            .collect();
        store.write(|tx| {
            let review_id = reviews::ensure_active(tx, &target, now)?;
            commits::seed(tx, &review_id, &members)
        })
    })
    .await?;

    Ok(())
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
pub async fn add_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
        let now = trunk_review::reviewdb::now_secs();
        store.write(|tx| {
            let review_id = reviews::ensure_active(tx, &target, now)?;
            let subject = member_subject(&repo, &snapshots::get(tx, &target)?, &oid);
            commits::add(tx, &review_id, &oid, &subject)
        })
    })
    .await?;

    Ok(())
}

/// The subject a commit-set member is stored under: a current snapshot's
/// synthetic label, a real commit's summary, or '' when neither resolves.
/// Resolved once, at add time — the doc renders from the stored value with no
/// repository open, and a snapshot gc later collects keeps the label it
/// was added under (ruling 2026-08-31).
fn member_subject(repo: &git2::Repository, snaps: &snapshots::RepoSnapshots, oid: &str) -> String {
    use trunk_review::snapshot::SnapshotKind;

    for kind in [SnapshotKind::Workdir, SnapshotKind::Index] {
        if snaps.for_kind(kind) == Some(oid) {
            return kind.label().to_string();
        }
    }

    commit_summary(repo, oid)
}

fn commit_summary(repo: &git2::Repository, oid: &str) -> String {
    git2::Oid::from_str(oid)
        .ok()
        .and_then(|o| repo.find_commit(o).ok())
        .map(|commit| summary(&commit))
        .unwrap_or_default()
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
pub async fn remove_review_commit<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    oid: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<(), String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    write_and_notify(&activity, &app, &canonical, move || {
        store.write(|tx| {
            let Some(review_id) = reviews::active(tx, &target)? else {
                return Ok(());
            };
            commits::remove(tx, &review_id, &oid)
        })
    })
    .await?;

    Ok(())
}

/// The commits of the review `review_id` names, else of the active one, in graph
/// order. Read-only, no emit.
///
/// Dual path-keying: the commit set is read by CANONICAL key from the store; the
/// graph order comes from `CommitCache` by RAW path.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn list_session_commits<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    cache: State<'_, CommitCache>,
    app: AppHandle<R>,
) -> Result<Vec<SessionCommit>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let graph = cache
        .snapshot(&path)
        .ok_or_else(|| TrunkError::new("not_open", "Repository not open").to_json())?;

    blocking_store(&activity, move || {
        let (picked, threaded, snapshot_oids) = store.read(|conn| {
            let (picked, threaded) =
                match reviews::requested_or_active(conn, &canonical, review_id.as_deref())? {
                    Some(id) => (
                        commits::list(conn, &id)?
                            .into_iter()
                            .map(|c| c.oid)
                            .collect(),
                        commits::threaded(conn, &id)?,
                    ),
                    None => (vec![], vec![]),
                };
            // The repo holds only its current pair of snapshots, but a thread
            // keeps an older one alive, and the mint record still names it.
            let mut snapshot_oids = snapshots::get(conn, &canonical)?.oids();
            for oid in &threaded {
                if minted::was_minted(conn, &canonical, oid)? {
                    snapshot_oids.push(oid.clone());
                }
            }
            Ok((picked, threaded, snapshot_oids))
        })?;

        let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;
        Ok(review_commits(
            &picked,
            &threaded,
            &snapshot_oids,
            &graph.select(
                picked
                    .iter()
                    .chain(&threaded)
                    .filter_map(|oid| git2::Oid::from_str(oid).ok()),
            ),
            &repo,
        ))
    })
    .await
}

// ── Snapshots ────────────────────────────────────────────────────────────────

/// Get-or-create the repo's snapshot for `kind` and return its OID.
///
/// The stored OID is `decide_snapshot`'s `prior`: on an unchanged tree it is
/// reused, so a submit does not mint a redundant snapshot commit. The snapshot
/// is pinned by a keepalive ref and this function never unpins anything. A
/// superseded pin outlives its snapshot until `sweep_unanchored_pins` reclaims
/// it: a submit resolves its snapshot and lands its thread in two separate
/// calls, so pruning on the supersession that falls between them would unpin
/// the commit an in-flight thread is about to anchor to (TRUNK-61).
///
/// # Errors
///
/// Returns the git error when the repository will not open or the snapshot
/// will not build, and whatever the store returns when the write fails.
pub fn ensure_review_snapshot_inner(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    kind: trunk_review::snapshot::SnapshotKind,
    now: i64,
) -> Result<String, TrunkError> {
    use trunk_review::snapshot::{decide_snapshot, keep_snapshot_ref};

    let prior = store.read(|conn| {
        Ok(snapshots::get(conn, canonical)?
            .for_kind(kind)
            .map(str::to_owned))
    })?;

    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;
    let prior_oid = match prior {
        Some(s) => Some(git2::Oid::from_str(&s).map_err(TrunkError::from)?),
        None => None,
    };
    // Pin and record under one lock, for the same reason the sweep does its own
    // git work inside its transaction: a ref pinned before its row is written
    // is a snapshot the sweep can see as garbage while a composer already holds
    // it. The two stores, git and SQLite, have to move together or the gap
    // between them is a window (TRUNK-64).
    let oid = store.write(|tx| {
        let (oid, _) = decide_snapshot(&repo, kind, prior_oid)?;
        keep_snapshot_ref(&repo, oid)?;

        let oid = oid.to_string();
        snapshots::set(tx, canonical, kind, &oid, now)?;
        pins::mark_minted(tx, canonical, &oid, now)?;
        // Here and never in `pins::mark_minted`, which `pins::reconcile` also
        // calls for any ref it finds in the keepalive namespace.
        minted::record(tx, canonical, &oid)?;

        Ok(oid)
    })?;

    Ok(oid)
}

/// Recompute every thread's `stale` flag against the repo as it stands now,
/// returning how many rows changed.
///
/// Staleness is decided against the working tree and index as they are at this
/// instant, not against `repo_snapshots`. That pointer moves only when a comment
/// is submitted (`ensure_review_snapshot_inner` is its only writer, and
/// `DiffPanel` calls it on submit alone), so a recompute reading it would
/// compare a thread's snapshot against itself and never find one superseded —
/// which is the whole event this runs on.
///
/// A snapshot commit's tree is the tree it captured, so a thread is current
/// exactly when its commit's tree still equals one of the two trees the repo
/// would capture now. The real index is compared directly, without writing a
/// tree object. The worktree tree is built lazily in a memory-only object
/// database. Nothing on this path may write or freshen repository data.
///
/// An anchor oid the repository cannot resolve to a commit is stale whatever
/// kind of commit it was, because the code it describes is unreachable and the
/// thread's excerpt is the only surviving copy. Only an absence counts. A read
/// that fails any other way fails the pass and leaves every marker as it
/// stands, because a repack can fail a read of a live commit for one pass.
///
/// # Errors
///
/// Returns the git error when the repository will not open, an anchor object
/// is present and will not read, or its trees will not build, and whatever the
/// store returns when the write fails.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub fn recompute_staleness(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
) -> Result<usize, TrunkError> {
    use std::cell::RefCell;
    use trunk_review::reviewdb::minted::Provenance;
    use trunk_review::reviewdb::stale::SnapshotStanding;
    use trunk_review::snapshot::{in_memory_workdir_tree_oid, tree_matches_index};

    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;
    let current_workdir_tree = RefCell::new(None);

    let standing_of = |oid: &str, provenance: Provenance| {
        let Ok(parsed) = git2::Oid::from_str(oid) else {
            return Ok(SnapshotStanding::NotASnapshot);
        };

        let commit = match repo.find_commit(parsed) {
            Ok(commit) => commit,
            Err(absent) if absent.code() == git2::ErrorCode::NotFound => {
                return Ok(SnapshotStanding::Collected);
            }
            Err(unreadable) => return Err(unreadable.into()),
        };

        if !provenance.names_a_snapshot(&commit) {
            return Ok(SnapshotStanding::NotASnapshot);
        }

        let snapshot_tree = commit.tree()?;

        if tree_matches_index(&repo, &snapshot_tree)? {
            return Ok(SnapshotStanding::Current);
        }

        let cached_workdir_tree = *current_workdir_tree.borrow();
        let workdir_tree = if let Some(oid) = cached_workdir_tree {
            oid
        } else {
            let oid = in_memory_workdir_tree_oid(Path::new(repo_path))?;
            current_workdir_tree.replace(Some(oid));
            oid
        };

        Ok(if snapshot_tree.id() == workdir_tree {
            SnapshotStanding::Current
        } else {
            SnapshotStanding::Superseded
        })
    };

    // Refuse links at every path component. A thread's pinned path is stored
    // text, and an unavailable or non-text file simply reads as absent, which
    // marks the pin stale.
    let read_working_tree_file =
        |file_path: &str| match trunk_git::blob_reader::read_working_tree_file_without_links(
            &repo, file_path,
        )
        .ok()?
        {
            WorkingTreeFile::Binary { .. } => None,
            WorkingTreeFile::Text(bytes) => String::from_utf8(bytes).ok(),
        };

    trunk_review::reviewdb::stale::recompute(
        store,
        canonical,
        &standing_of,
        &read_working_tree_file,
    )
}

/// Refresh the ref-dependent part of a thread's state without observing local files.
/// # Errors
/// Returns the store or repository observation error.
pub fn recompute_ref_staleness(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
) -> Result<usize, TrunkError> {
    use trunk_review::reviewdb::minted::Provenance;
    let repo = git2::Repository::open(repo_path)?;

    trunk_review::reviewdb::stale::recompute_refs(store, canonical, &|oid, provenance| {
        let Ok(oid) = git2::Oid::from_str(oid) else {
            return Ok(Some(false));
        };

        match repo.find_commit(oid) {
            Ok(commit) => Ok((!provenance.names_a_snapshot(&commit)).then_some(false)),
            Err(error) if error.code() == git2::ErrorCode::NotFound => {
                Ok((provenance == Provenance::Unrecorded).then_some(true))
            }
            Err(error) => Err(error.into()),
        }
    })
}

/// Resolve anchors after remote refs change, retaining current-file projections.
/// # Errors
/// Returns the store or repository read error.
pub fn resolve_thread_refs_inner(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    review_id: Option<&str>,
) -> Result<Vec<CommentResolution>, TrunkError> {
    let threads = store.read(|conn| {
        let Some(id) = reviews::requested_or_active(conn, canonical, review_id)? else {
            return Ok(vec![]);
        };
        threads::list_for_review(conn, &id, trunk_review::types::Channel::Human)
    })?;
    let repo = git2::Repository::open(repo_path)?;
    let anchors = threads
        .into_iter()
        .filter(|thread| thread.content_pin.is_none())
        .collect();
    Ok(resolve_all(&as_comments(anchors), &repo))
}

/// Delete the keepalive refs of snapshots that are finished with.
///
/// A pin is reclaimable only when a thread once anchored to it and no thread
/// anchors to it now. "Nothing anchors to it right now" is not enough on its
/// own: a comment is submitted as two separate calls, so a snapshot minted for
/// a submit still in flight looks identical to an abandoned one (TRUNK-61). A
/// snapshot that has carried a thread can never be named again once its threads
/// are gone — unless it is handed out afresh, which re-protects it.
///
/// The record is reconciled against the refs first, so a pin minted before the
/// record existed is adopted rather than ignored, and a row for a ref that is
/// gone is dropped.
///
/// **Everything happens in one transaction, git included.** Deciding a pin is
/// garbage and then deleting its ref later is what this mechanism kept getting
/// wrong: six defects, four guards, each blind to some change in the window
/// between. There is no window here. A ref deletion costs ~0.1ms and the sweep
/// runs on the blocking pool, never the async runtime, so holding the store's
/// connection mutex across it is cheaper than the guards it replaces.
///
/// A ref that will not delete is skipped, not fatal: it keeps its row and the
/// next sweep tries again. The transaction still commits, because the rows it
/// drops describe refs that are actually gone.
///
/// # Errors
///
/// Returns the git error when the repository will not open or its pins will
/// not enumerate, and whatever the store returns when the write fails.
pub fn sweep_unanchored_pins(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    now: i64,
) -> Result<usize, TrunkError> {
    use trunk_review::snapshot::{pinned_snapshot_oids, prune_snapshot_ref};

    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;

    store.write_quiet(|tx| {
        let pinned = pinned_snapshot_oids(&repo)?;
        let on_disk: Vec<String> = pinned.iter().map(git2::Oid::to_string).collect();
        pins::reconcile(tx, canonical, &on_disk, now)?;

        let anchored = threads::anchored_oids(tx, canonical)?;
        let eligible = pins::reclaimable(tx, canonical, now)?;
        let current = snapshots::get(tx, canonical)?.oids();

        let mut reclaimed = 0;
        for oid in &pinned {
            let text = oid.to_string();
            if !eligible.contains(&text) || anchored.contains(&text) || current.contains(&text) {
                continue;
            }

            match prune_snapshot_ref(&repo, *oid) {
                Ok(()) => {
                    pins::forget(tx, canonical, std::slice::from_ref(&text))?;
                    reclaimed += 1;
                }
                Err(e) => eprintln!(
                    "pin {} in {} could not be unpinned: {}",
                    text,
                    canonical.display(),
                    e.message
                ),
            }
        }

        Ok(reclaimed)
    })
}

/// The repo's two current snapshot pins, one per kind.
///
/// # Errors
///
/// Returns whatever the store returns when the read fails.
pub fn read_snapshots_inner(
    store: &Store,
    canonical: &Path,
) -> Result<snapshots::RepoSnapshots, TrunkError> {
    store.read(|conn| snapshots::get(conn, canonical))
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
pub async fn ensure_review_snapshot<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    kind: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<String, String> {
    use trunk_review::snapshot::SnapshotKind;
    let snapshot_kind = match kind.as_str() {
        "workdir" => SnapshotKind::Workdir,
        "index" => SnapshotKind::Index,
        other => {
            return Err(
                TrunkError::new("bad_request", format!("unknown snapshot kind: {other}")).to_json(),
            );
        }
    };

    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    let target = canonical.clone();
    let oid = write_and_notify(&activity, &app, &canonical, move || {
        let now = trunk_review::reviewdb::now_secs();
        ensure_review_snapshot_inner(&store, &target, &path, snapshot_kind, now)
    })
    .await?;

    Ok(oid)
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
pub async fn get_review_snapshots<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<snapshots::RepoSnapshots, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || read_snapshots_inner(&store, &canonical)).await
}

// ── Resolution and the review doc ────────────────────────────────────────────

/// A thread as the anchor resolver wants it. The resolver predates threads and
/// takes the comment shape; mapping here keeps it untouched.
fn as_comments(threads: Vec<threads::Thread>) -> Vec<trunk_review::types::Comment> {
    threads
        .into_iter()
        .map(|t| trunk_review::types::Comment {
            id: t.id,
            text: t.text,
            anchor: t.anchor,
            cached_excerpt: t.cached_excerpt,
            commit_oid: t.commit_oid,
            content_pin: t.content_pin,
            whole_file: t.whole_file,
        })
        .collect()
}

/// Eagerly resolve every thread's anchor against the live repo: one
/// `CommentResolution` per thread so the panel shows orphan badges at load
/// without a click. Read-only.
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn resolve_threads<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: Option<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<Vec<CommentResolution>, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;

    blocking_store(&activity, move || {
        let threads = store.read(|conn| {
            let Some(review_id) =
                reviews::requested_or_active(conn, &canonical, review_id.as_deref())?
            else {
                return Ok(vec![]);
            };
            threads::list_for_review(conn, &review_id, trunk_review::types::Channel::Human)
        })?;

        let repo = git2::Repository::open(&path).map_err(TrunkError::from)?;

        Ok(resolve_all(&as_comments(threads), &repo))
    })
    .await
}

/// Open `repo_path` for its two path facts and assemble the review doc from
/// store rows, holding only the threads `shown` names; see
/// `trunk_review::doc::render_review_doc` for the assembly itself.
///
/// # Errors
///
/// Returns the git error when `repo_path` will not open, `not_found` when
/// `review_id` names no review, and whatever the store returns when the read
/// fails.
pub fn generate_review_doc_inner(
    store: &Store,
    canonical: &Path,
    repo_path: &str,
    review_id: &str,
    shown: &[String],
    environment: &Environment,
) -> Result<String, TrunkError> {
    // The repository contributes two path facts and nothing else — content
    // (subjects, excerpts) is stored, which is what lets the CLI render the
    // same doc with the repo closed.
    let repo = git2::Repository::open(repo_path).map_err(TrunkError::from)?;

    trunk_review::doc::render_review_doc(
        store,
        canonical,
        review_id,
        trunk_review::types::Channel::Human,
        &trunk_review::doc::Shown::Only(shown),
        repo.workdir(),
        repo.path(),
        environment,
    )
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
pub async fn generate_review_doc<R: Runtime>(
    activity: crate::activity::Activity,
    path: String,
    review_id: String,
    thread_ids: Vec<String>,
    state: State<'_, RepoState>,
    store: State<'_, ReviewStoreState>,
    app: AppHandle<R>,
) -> Result<String, String> {
    let (canonical, store) = prepare(&activity, &path, &state, &store, &app).await?;
    let environment = app.state::<Environment>().inner().clone();

    blocking_store(&activity, move || {
        generate_review_doc_inner(
            &store,
            &canonical,
            &path,
            &review_id,
            &thread_ids,
            &environment,
        )
    })
    .await
}

/// The canonical path the backend keys this repo's reviews by.
///
/// The `reviews-changed` payload is that string, so the frontend filters on it without
/// re-canonicalizing (it cannot call `std::fs::canonicalize`).
///
/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn canonical_repo_path(
    _activity: crate::activity::Activity,
    path: String,
    state: State<'_, RepoState>,
) -> Result<String, String> {
    let state_map = state.snapshot();
    let canonical = canonical_of(&path, &state_map).map_err(|e| e.to_json())?;

    Ok(canonical.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Canonicalizing here is what makes a repo opened through a symlink reach
    /// the same reviews — every `_inner` test canonicalizes in its own body, so
    /// this seam is the one place the behavior is observable.
    #[test]
    fn a_symlinked_repo_resolves_to_the_same_key() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("repo");
        std::fs::create_dir(&real).unwrap();
        let link = dir.path().join("link-to-repo");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let state_map =
            OpenRepos::from_iter([("real".to_string(), real), ("link".to_string(), link)]);

        assert_eq!(
            canonical_of("link", &state_map).unwrap(),
            canonical_of("real", &state_map).unwrap(),
        );
    }

    #[test]
    fn a_path_that_is_not_open_reports_not_open() {
        let err = canonical_of("nowhere", &OpenRepos::default()).unwrap_err();

        assert_eq!(err.code, "not_open");
    }
}
