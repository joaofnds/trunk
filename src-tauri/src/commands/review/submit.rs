use std::path::Path;

use tauri::{AppHandle, Runtime, State};
use trunk_git::blob_reader::WorkingTreeFile;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb::{Store, drafts, minted, pins, reviews, threads};

use super::repo_store::{prepare, write_and_notify};
use crate::state::{RepoState, ReviewStoreState};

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
