//! Comment resolvability: eager orphan classification.
//!
//! The panel needs orphan badges at load time, so every comment is
//! resolved up-front against the live object DB — a frontend "is the oid in
//! session.commits" check can't catch a deleted/renamed file or an
//! out-of-bounds range. Every comment gets one entry, resolved or not.

use crate::anchor::{Anchor, Side};
use crate::channel::Channel;
use crate::content_pin::ContentPin;
use crate::reviewdb::{Store, reviews, threads};
use crate::target::{Scope, Target};
use serde::Serialize;
use std::path::Path;
use trunk_git::blob_reader::WorkingTreeFile;
use trunk_git::error::TrunkError;
use ts_rs::TS;

/// Why a comment no longer resolves against the repo.
///
/// `PascalCase` strings, NO `rename_all`, as `Source` and `Side` have; the TS
/// `OrphanReason` union mirrors these variant names string-for-string.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub enum OrphanReason {
    /// The anchor/comment's commit is unknown to the repo (or its oid is unparseable).
    CommitGone,
    /// The file does not exist in the commit's tree on the anchor's side
    /// (includes a `Side::Old` anchor on a root commit, which has no parent tree).
    FileGone,
    /// The anchor's line range falls outside the blob's line count.
    LineOutOfRange,
    /// A current-file comment's pinned block occurs nowhere in the file. The
    /// file itself is present: a missing one is `FileGone`.
    ContentGone,
}

/// Per-comment resolvability.
///
/// Serialize, `snake_case` fields; `reason` is `None` (JSON `null`) when resolvable.
/// Mirrors the TS `CommentResolution` interface — do NOT
/// `skip_serializing_if` `reason`, the TS side expects the field present-and-null.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct CommentResolution {
    pub id: String,
    pub resolvable: bool,
    pub reason: Option<OrphanReason>,
}

/// How each thread of the review `review_id` names, or of the active one, resolves against
/// the repository. No review means no threads.
///
/// # Errors
///
/// Returns `not_found` when `review_id` names no review of this repository, and the store or
/// git error when either will not read.
pub fn of_review(
    store: &Store,
    repo_path: &Path,
    review_id: Option<&str>,
) -> Result<Vec<CommentResolution>, TrunkError> {
    let threads = targets(store, repo_path, review_id)?;
    let repo = git2::Repository::open(repo_path)?;

    Ok(resolve_all(threads, &repo))
}

/// As [`of_review`], for the threads whose target is in the history, which are the ones a
/// change to the refs can orphan.
///
/// # Errors
///
/// As [`of_review`].
pub fn of_commit_threads(
    store: &Store,
    repo_path: &Path,
    review_id: Option<&str>,
) -> Result<Vec<CommentResolution>, TrunkError> {
    let threads = targets(store, repo_path, review_id)?;
    let repo = git2::Repository::open(repo_path)?;
    let in_the_history = threads
        .into_iter()
        .filter(|(_, target)| !matches!(target, Target::CurrentFile { .. }));

    Ok(resolve_all(in_the_history, &repo))
}

fn targets(
    store: &Store,
    repo_path: &Path,
    review_id: Option<&str>,
) -> Result<Vec<(String, Target)>, TrunkError> {
    let threads = store.read(|conn| {
        let Some(review_id) = reviews::requested_or_active(conn, repo_path, review_id)? else {
            return Ok(Vec::new());
        };

        threads::list_for_review(conn, &review_id, Channel::Human)
    })?;

    Ok(threads
        .into_iter()
        .map(|thread| (thread.id, thread.target))
        .collect())
}

/// Resolve every thread, given as its id and what it is about, against the repo: exactly
/// one `CommentResolution` for each, never dropping one or panicking.
fn resolve_all(
    threads: impl IntoIterator<Item = (String, Target)>,
    repo: &git2::Repository,
) -> Vec<CommentResolution> {
    threads
        .into_iter()
        .map(|(id, target)| {
            let reason = classify(&target, repo).err();

            CommentResolution {
                id,
                resolvable: reason.is_none(),
                reason,
            }
        })
        .collect()
}

/// Classify the line range of a line-anchored comment against the repo. Returns
/// `Ok(())` when resolvable, `Err(reason)` for the orphan kind. Pure helper so
/// `resolve_all` reads as a flat per-comment match; never panics.
fn classify_anchor(anchor: &Anchor, repo: &git2::Repository) -> Result<(), OrphanReason> {
    let oid = git2::Oid::from_str(&anchor.commit_oid).map_err(|_| OrphanReason::CommitGone)?;
    let commit = repo
        .find_commit(oid)
        .map_err(|_| OrphanReason::CommitGone)?;

    // Side semantics: New reads the commit's own tree; Old
    // reads the parent's tree, and a root commit (no parent) is FileGone on Old.
    let tree = match anchor.side {
        Side::New => commit.tree().map_err(|_| OrphanReason::FileGone)?,
        Side::Old => commit
            .parent(0)
            .map_err(|_| OrphanReason::FileGone)?
            .tree()
            .map_err(|_| OrphanReason::FileGone)?,
    };

    let entry = tree
        .get_path(Path::new(&anchor.file_path))
        .map_err(|_| OrphanReason::FileGone)?;
    let blob = repo
        .find_blob(entry.id())
        .map_err(|_| OrphanReason::FileGone)?;

    // 1-based inclusive bounds matching the diff and full-file capture. `str::lines()`
    // does NOT count a trailing newline as a final empty line, so a comment on the
    // exact last line (end_line == line_count) is in-range.
    let line_count =
        u32::try_from(String::from_utf8_lossy(blob.content()).lines().count()).unwrap_or(u32::MAX);
    // The Anchor struct has no validating constructor (just Deserialize), so a
    // corrupted session file or a future capture bug could produce an inverted
    // range (start_line > end_line). The classifier is the chokepoint every
    // comment funnels through, so enforce the invariant here.
    if anchor.start_line >= 1
        && anchor.end_line >= anchor.start_line
        && anchor.end_line <= line_count
    {
        Ok(())
    } else {
        Err(OrphanReason::LineOutOfRange)
    }
}

/// The working-tree text a content pin names. A file that will not read as
/// text is gone as far as the comment is concerned.
fn read_pinned_file(pin: &ContentPin, repo: &git2::Repository) -> Result<String, OrphanReason> {
    let file = trunk_git::blob_reader::read_working_tree_file_without_links(repo, &pin.file_path)
        .map_err(|_| OrphanReason::FileGone)?;
    match file {
        WorkingTreeFile::Binary { .. } => Err(OrphanReason::FileGone),
        WorkingTreeFile::Text(bytes) => {
            String::from_utf8(bytes).map_err(|_| OrphanReason::FileGone)
        }
    }
}

/// Classify a content pin against the working tree. The file must be readable
/// and its pinned block must still occur in it; where it does not, the thread
/// is an orphan even though nothing about the repository's history changed. A
/// thread about the whole file needs only the file: an edit makes it stale,
/// and the file is still there to open.
fn classify_pin(
    pin: &ContentPin,
    scope: Scope,
    repo: &git2::Repository,
) -> Result<(), OrphanReason> {
    let text = read_pinned_file(pin, repo)?;

    if scope == Scope::WholeFile || crate::content_pin::occurs(&text, &pin.block) {
        Ok(())
    } else {
        Err(OrphanReason::ContentGone)
    }
}

/// A note on a whole commit resolves for as long as the commit exists.
fn classify_commit(oid: &str, repo: &git2::Repository) -> Result<(), OrphanReason> {
    git2::Oid::from_str(oid)
        .and_then(|oid| repo.find_commit(oid))
        .map(|_| ())
        .map_err(|_| OrphanReason::CommitGone)
}

fn classify(target: &Target, repo: &git2::Repository) -> Result<(), OrphanReason> {
    match target {
        Target::Diff { anchor, .. } => classify_anchor(anchor, repo),
        Target::Commit(oid) => classify_commit(oid, repo),
        Target::CurrentFile { pin, scope } => classify_pin(pin, *scope, repo),
        Target::None => Err(OrphanReason::CommitGone),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod current_file_tests;
