use std::path::Path;

use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use crate::content_pin::{self, Selection};
use crate::delivery::Delivery;
use crate::reviewdb::ids::ThreadId;
use crate::reviewdb::threads::NewThread;
use crate::reviewdb::{Store, drafts, minted, pins, reviews, threads};
use crate::snapshot;
use crate::target::Target;

/// The review, the thread and the draft change in one transaction, since a review left
/// behind with no thread could be neither sent nor explained.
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
    let landed = store.write(|connection| {
        let review_id = reviews::ensure_active(connection, repo_path, now)?;
        let unpinned = take_snapshot(connection, repo_path, &new.target, now)?;
        if was_drafted(&new.target) {
            drafts::delete(connection, repo_path)?;
        }

        Ok(Landed {
            thread_id: threads::insert(connection, &review_id, new, now)?,
            unpinned,
        })
    })?;

    // The comment is stored either way, so failing here would invite sending it twice.
    if let Some(oid) = landed.unpinned
        && let Err(error) = repin(repo_path, oid)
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
    unpinned: Option<CommitId>,
}

/// Only the mint record tells a reclaimed snapshot from a commit the user made, which
/// has no pin to restore whatever author it claims.
fn take_snapshot(
    connection: &rusqlite::Connection,
    repo_path: &Path,
    target: &Target,
    now: i64,
) -> Result<Option<CommitId>, TrunkError> {
    let Some(oid) = target.commit() else {
        return Ok(None);
    };

    let restored =
        pins::mark_anchored(connection, repo_path, oid, now)? == pins::Anchored::Restored;
    let reclaimed = restored && minted::was_minted(connection, repo_path, oid)?;

    Ok(reclaimed.then_some(oid))
}

/// A note on a whole commit has a field of its own and leaves a half-typed comment
/// alone.
const fn was_drafted(target: &Target) -> bool {
    match target {
        Target::Diff { .. } | Target::CurrentFile { .. } | Target::None => true,
        Target::Commit(_) => false,
    }
}

fn repin(repo_path: &Path, oid: CommitId) -> Result<(), TrunkError> {
    let repo = git2::Repository::open(repo_path)?;

    snapshot::keep_snapshot_ref(&repo, oid.oid())
}

#[derive(Debug)]
pub struct CurrentFileComment {
    pub file_path: String,
    pub selection: Selection,
    pub text: String,
    pub delivery: Delivery,
}

/// The text is read here and not taken from the caller, so that the pin and the file
/// agree about what was selected.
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
            scope: comment.selection.into(),
        },
        delivery: comment.delivery,
    };

    submit(store, repo_path, new, now)
}
