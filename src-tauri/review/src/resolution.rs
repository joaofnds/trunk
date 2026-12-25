//! Comment resolvability: eager orphan classification.
//!
//! The panel needs orphan badges at load time, so every comment is
//! resolved up-front against the live object DB — a frontend "is the oid in
//! session.commits" check can't catch a deleted/renamed file or an
//! out-of-bounds range. Every comment gets one entry, resolved or not.

use crate::anchor::{Anchor, Side};
use crate::channel::Channel;
use crate::content_pin::{self, ContentPin};
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::{Store, reviews, threads};
use crate::target::{Scope, Target};
use serde::Serialize;
use std::path::Path;
use trunk_git::commit;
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
    /// The code may be there, and the repository or the file would not read.
    Unreadable,
}

/// Per-comment resolvability.
///
/// Serialize, `snake_case` fields; `reason` is `None` (JSON `null`) when resolvable.
/// Mirrors the TS `CommentResolution` interface — do NOT
/// `skip_serializing_if` `reason`, the TS side expects the field present-and-null.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct CommentResolution {
    pub id: ThreadId,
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
    review_id: Option<&ReviewId>,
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
    review_id: Option<&ReviewId>,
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
    review_id: Option<&ReviewId>,
) -> Result<Vec<(ThreadId, Target)>, TrunkError> {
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
    threads: impl IntoIterator<Item = (ThreadId, Target)>,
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
    let commit = find_commit(repo, &anchor.commit_oid)?;

    // Side semantics: New reads the commit's own tree; Old
    // reads the parent's tree, and a root commit (no parent) is FileGone on Old.
    let tree = match anchor.lines.side {
        Side::New => commit.tree(),
        Side::Old if commit.parent_count() == 0 => return Err(OrphanReason::FileGone),
        Side::Old => commit.parent(0).and_then(|parent| parent.tree()),
    }
    .map_err(|_| OrphanReason::Unreadable)?;

    let entry = tree
        .get_path(Path::new(&anchor.lines.file_path))
        .map_err(|error| match error.code() {
            git2::ErrorCode::NotFound => OrphanReason::FileGone,
            _ => OrphanReason::Unreadable,
        })?;
    if entry.kind() != Some(git2::ObjectType::Blob) {
        return Err(OrphanReason::FileGone);
    }

    let blob = repo
        .find_blob(entry.id())
        .map_err(|_| OrphanReason::Unreadable)?;

    // 1-based inclusive bounds matching the diff and full-file capture. `str::lines()`
    // does NOT count a trailing newline as a final empty line, so a comment on the
    // exact last line (end_line == line_count) is in-range.
    let line_count =
        u32::try_from(String::from_utf8_lossy(blob.content()).lines().count()).unwrap_or(u32::MAX);
    // The Anchor struct has no validating constructor (just Deserialize), so a
    // corrupted session file or a future capture bug could produce an inverted
    // range (start_line > end_line). The classifier is the chokepoint every
    // comment funnels through, so enforce the invariant here.
    if anchor.lines.start_line >= 1
        && anchor.lines.end_line >= anchor.lines.start_line
        && anchor.lines.end_line <= line_count
    {
        Ok(())
    } else {
        Err(OrphanReason::LineOutOfRange)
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
    let text = content_pin::text_of(repo, &pin.file_path)
        .map_err(|_| OrphanReason::Unreadable)?
        .ok_or(OrphanReason::FileGone)?;

    if scope == Scope::WholeFile || pin.line_in(&text).is_some() {
        Ok(())
    } else {
        Err(OrphanReason::ContentGone)
    }
}

/// A note on a whole commit resolves for as long as the commit exists.
fn classify_commit(oid: &str, repo: &git2::Repository) -> Result<(), OrphanReason> {
    find_commit(repo, oid).map(|_| ())
}

fn find_commit<'repo>(
    repo: &'repo git2::Repository,
    oid: &str,
) -> Result<git2::Commit<'repo>, OrphanReason> {
    let oid = git2::Oid::from_str(oid).map_err(|_| OrphanReason::CommitGone)?;

    commit::find(repo, oid)
        .map_err(|_| OrphanReason::Unreadable)?
        .ok_or(OrphanReason::CommitGone)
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
