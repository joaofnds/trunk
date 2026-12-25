use crate::anchor::{Anchor, Side};
use crate::channel::Channel;
use crate::content_pin::{self, ContentPin};
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::{Store, reviews, threads};
use crate::target::{Scope, Target};
use serde::Serialize;
use std::path::Path;
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::tree_entry;
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub enum OrphanReason {
    CommitGone,
    FileGone,
    LineOutOfRange,
    ContentGone,
    Unreadable,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub struct CommentResolution {
    pub id: ThreadId,
    pub resolvable: bool,
    pub reason: Option<OrphanReason>,
}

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

fn classify_anchor(
    anchor: &Anchor,
    scope: Scope,
    repo: &git2::Repository,
) -> Result<(), OrphanReason> {
    let commit = find_commit(repo, anchor.commit_oid)?;

    // Side semantics: New reads the commit's own tree; Old
    // reads the parent's tree, and a root commit (no parent) is FileGone on Old.
    let tree = match anchor.lines.side {
        Side::New => commit.tree(),
        Side::Old if commit.parent_count() == 0 => return Err(OrphanReason::FileGone),
        Side::Old => commit.parent(0).and_then(|parent| parent.tree()),
    }
    .map_err(|_| OrphanReason::Unreadable)?;

    let entry = tree_entry::at(&tree, Path::new(&anchor.lines.file_path))
        .map_err(|_| OrphanReason::Unreadable)?
        .filter(|entry| entry.kind() == Some(git2::ObjectType::Blob))
        .ok_or(OrphanReason::FileGone)?;

    if scope == Scope::WholeFile {
        return Ok(());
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

fn classify_commit(oid: CommitId, repo: &git2::Repository) -> Result<(), OrphanReason> {
    find_commit(repo, oid).map(|_| ())
}

fn find_commit(repo: &git2::Repository, oid: CommitId) -> Result<git2::Commit<'_>, OrphanReason> {
    commit::find(repo, oid.oid())
        .map_err(|_| OrphanReason::Unreadable)?
        .ok_or(OrphanReason::CommitGone)
}

fn classify(target: &Target, repo: &git2::Repository) -> Result<(), OrphanReason> {
    match target {
        Target::Diff { anchor, scope } => classify_anchor(anchor, *scope, repo),
        Target::Commit(oid) => classify_commit(*oid, repo),
        Target::CurrentFile { pin, scope } => classify_pin(pin, *scope, repo),
        Target::None => Err(OrphanReason::CommitGone),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod current_file_tests;
