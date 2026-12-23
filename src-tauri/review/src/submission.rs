//! Submitting a comment into the review a repository has active.

use crate::reviewdb::ids::ThreadId;
use std::path::Path;

use trunk_git::error::TrunkError;

use crate::content_pin::{self, Selection};
use crate::delivery::Delivery;
use crate::reviewdb::threads::NewThread;
use crate::reviewdb::{Store, drafts, minted, pins, reviews, threads};
use crate::snapshot;
use crate::target::Target;

/// Add `new` to the active review of the repository at `repo_path`, starting a review
/// when none is active, and return the thread's id.
///
/// The review, the thread and the draft it was written in change in one transaction. A
/// review left behind with no thread could be neither sent nor explained.
///
/// # Errors
///
/// Returns whatever the store returns when the transaction fails, with nothing written.
pub fn submit(
    store: &Store,
    repo_path: &Path,
    new: NewThread,
    now: i64,
) -> Result<ThreadId, TrunkError> {
    let landed = store.write(|conn| {
        let review_id = reviews::ensure_active(conn, repo_path, now)?;
        let unpinned = take_snapshot(conn, repo_path, &new.target, now)?;
        if was_drafted(&new.target) {
            drafts::delete(conn, repo_path)?;
        }

        Ok(Landed {
            thread_id: threads::insert(conn, &review_id, new, now)?,
            unpinned,
        })
    })?;

    // The comment is stored either way, so failing here would invite sending it twice.
    if let Some(oid) = landed.unpinned
        && let Err(error) = repin(repo_path, &oid)
    {
        eprintln!(
            "re-pin failed for {oid} in {}: {}",
            repo_path.display(),
            error.message
        );
    }

    Ok(landed.thread_id)
}

struct Landed {
    thread_id: ThreadId,
    /// The snapshot the thread is on, when a sweep reclaimed its pin before this submit.
    unpinned: Option<String>,
}

/// Record that a thread sits on the snapshot `target` names, and answer the snapshot when
/// its pin was reclaimed while the comment was being written.
///
/// Only the mint record tells a reclaimed snapshot from a commit the user made, which has
/// no pin to restore whatever author it claims.
fn take_snapshot(
    conn: &rusqlite::Connection,
    repo_path: &Path,
    target: &Target,
    now: i64,
) -> Result<Option<String>, TrunkError> {
    let Some(oid) = target.commit() else {
        return Ok(None);
    };

    let restored = pins::mark_anchored(conn, repo_path, oid, now)? == pins::Anchored::Restored;
    let reclaimed = restored && minted::was_minted(conn, repo_path, oid)?;

    Ok(reclaimed.then(|| oid.to_owned()))
}

/// Whether a comment on `target` was written in the composer, whose text is the draft. A
/// note on a whole commit has a field of its own and leaves a half-typed comment alone.
const fn was_drafted(target: &Target) -> bool {
    match target {
        Target::Diff { .. } | Target::CurrentFile { .. } | Target::None => true,
        Target::Commit(_) => false,
    }
}

fn repin(repo_path: &Path, oid: &str) -> Result<(), TrunkError> {
    let repo = git2::Repository::open(repo_path)?;

    snapshot::keep_snapshot_ref(&repo, git2::Oid::from_str(oid)?)
}

/// A comment on a tracked file as the working tree has it.
#[derive(Debug)]
pub struct CurrentFileComment {
    pub file_path: String,
    pub selection: Selection,
    pub text: String,
    pub delivery: Delivery,
}

/// Submit `comment` as [`submit`] does, pinned to what its selection holds now.
///
/// The text is read here and not taken from the caller, so that the pin and the file
/// agree about what was selected. Nothing is written into the repository.
///
/// # Errors
///
/// Returns what [`content_pin::of_tracked_file`] returns for the selection, and what
/// [`submit`] returns.
pub fn submit_on_current_file(
    store: &Store,
    repo_path: &Path,
    comment: CurrentFileComment,
    now: i64,
) -> Result<ThreadId, TrunkError> {
    let repo = git2::Repository::open(repo_path)?;
    let pin = content_pin::of_tracked_file(&repo, &comment.file_path, comment.selection)?;
    let new = NewThread {
        text: comment.text,
        cached_excerpt: Some(pin.block.clone()),
        target: Target::CurrentFile {
            pin,
            scope: comment.selection.scope(),
        },
        delivery: comment.delivery,
    };

    submit(store, repo_path, new, now)
}
