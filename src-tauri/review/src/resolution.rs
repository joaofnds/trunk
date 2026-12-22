//! Comment resolvability: eager orphan classification.
//!
//! The panel needs orphan badges at load time, so every comment is
//! resolved up-front against the live object DB — a frontend "is the oid in
//! session.commits" check can't catch a deleted/renamed file or an
//! out-of-bounds range. The classifier mirrors `intersect_graph_order`: pure,
//! one entry per input, never drops, never panics.

use crate::types::Comment;
use serde::Serialize;
use std::path::Path;
use trunk_git::blob_reader::WorkingTreeFile;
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

/// Classify the line range of a line-anchored comment against the repo. Returns
/// `Ok(())` when resolvable, `Err(reason)` for the orphan kind. Pure helper so
/// `resolve_all` reads as a flat per-comment match; never panics.
pub(crate) fn classify_anchor(
    anchor: &crate::types::Anchor,
    repo: &git2::Repository,
) -> Result<(), OrphanReason> {
    use crate::types::Side;

    // The anchor carries its OWN commit_oid (the commit the line numbers index
    // into), distinct from a commit-level comment's top-level commit_oid.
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
fn read_pinned_file(
    pin: &crate::types::ContentPin,
    repo: &git2::Repository,
) -> Result<String, OrphanReason> {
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
/// and its pinned block must still occur in it; where it does not, the comment
/// is an orphan even though nothing about the repository's history changed. A
/// comment about the whole file needs only the file: an edit makes it stale,
/// and the file is still there to open.
fn classify_pin(
    comment: &Comment,
    pin: &crate::types::ContentPin,
    repo: &git2::Repository,
) -> Result<(), OrphanReason> {
    let text = read_pinned_file(pin, repo)?;

    if comment.whole_file || crate::reviewdb::stale::block_occurs(&text, &pin.block) {
        Ok(())
    } else {
        Err(OrphanReason::ContentGone)
    }
}

/// Resolve every comment against the repo, returning exactly one `CommentResolution`
/// per input (count in == count out) — never dropping or panicking.
///
/// A current-file comment is classified against the working-tree file its pin
/// names. Commit-level comments (`anchor: None`) only need the commit to exist;
/// line-anchored comments run the full side-aware bound check.
#[must_use]
pub fn resolve_all(comments: &[Comment], repo: &git2::Repository) -> Vec<CommentResolution> {
    comments
        .iter()
        .map(|c| {
            if let Some(pin) = &c.content_pin {
                let reason = classify_pin(c, pin, repo).err();
                return CommentResolution {
                    id: c.id.clone(),
                    resolvable: reason.is_none(),
                    reason,
                };
            }

            let reason = match (&c.anchor, &c.commit_oid) {
                // Line-anchored: classify against the anchor's own commit/side/range.
                (Some(anchor), _) => classify_anchor(anchor, repo).err(),
                // Commit-level: resolvable iff the commit exists.
                (None, Some(commit_oid)) => {
                    match git2::Oid::from_str(commit_oid)
                        .ok()
                        .and_then(|oid| repo.find_commit(oid).ok())
                    {
                        Some(_) => None,
                        None => Some(OrphanReason::CommitGone),
                    }
                }
                // Neither anchor nor commit target (defensive; v1 backfill should
                // prevent it): no resolvable target → CommitGone, never a panic.
                (None, None) => Some(OrphanReason::CommitGone),
            };
            CommentResolution {
                id: c.id.clone(),
                resolvable: reason.is_none(),
                reason,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod current_file_tests;
