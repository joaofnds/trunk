use std::path::Path;

use git2::{Commit, IndexEntry, Repository};

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::operation::heads::{cherry_pick_head, merge_heads, rebase_head, revert_head};
use crate::operation::in_progress::{OperationKind, extract_merge_source};
use crate::operation::prepared_message;
use crate::{head, tree_entry};

pub(super) fn current_label(
    repo: &Repository,
    side: &IndexEntry,
) -> Result<Option<String>, TrunkError> {
    let Some(head) = head::reference(repo)? else {
        return Ok(None);
    };

    let commit = head.peel_to_commit()?;
    if !supplies(&commit, side)? {
        return Ok(None);
    }

    Ok(Some(if head.is_branch() {
        String::from_utf8_lossy(head.shorthand_bytes()).into_owned()
    } else {
        CommitId::from(commit.id()).short()
    }))
}

pub(super) fn incoming_label(
    repo: &Repository,
    side: &IndexEntry,
) -> Result<Option<String>, TrunkError> {
    let Some(operation) = OperationKind::under_way(repo) else {
        return Ok(None);
    };

    let incoming = match operation {
        OperationKind::Merge => only_merged_commit(repo)?,
        OperationKind::CherryPick => cherry_pick_head(repo)?,
        OperationKind::Rebase => rebase_head(repo)?,
        OperationKind::Revert => return before_the_reverted_commit(repo, side),
        OperationKind::Bisect | OperationKind::ApplyMailbox => None,
    };

    let Some(commit) = incoming else {
        return Ok(None);
    };

    if !supplies(&commit, side)? {
        return Ok(None);
    }

    let id = CommitId::from(commit.id()).short();

    Ok(Some(match operation {
        OperationKind::Merge => merged_name(repo, &commit)?.unwrap_or(id),
        OperationKind::Rebase => format!("Replaying {id}"),
        OperationKind::CherryPick
        | OperationKind::Revert
        | OperationKind::Bisect
        | OperationKind::ApplyMailbox => id,
    }))
}

fn before_the_reverted_commit(
    repo: &Repository,
    side: &IndexEntry,
) -> Result<Option<String>, TrunkError> {
    let Some(reverted) = revert_head(repo)? else {
        return Ok(None);
    };

    for parent in reverted.parents() {
        if supplies(&parent, side)? {
            let id = CommitId::from(reverted.id()).short();
            return Ok(Some(format!("Before {id}")));
        }
    }

    Ok(None)
}

/// None for an octopus merge, whose index does not say which of its commits provided a
/// side.
fn only_merged_commit(repo: &Repository) -> Result<Option<Commit<'_>>, TrunkError> {
    match merge_heads(repo)?.as_slice() {
        [merged] => Ok(Some(repo.find_commit(merged.oid())?)),
        _ => Ok(None),
    }
}

fn merged_name(repo: &Repository, merged: &Commit<'_>) -> Result<Option<String>, TrunkError> {
    let message = prepared_message::read(repo)?;

    Ok(extract_merge_source(message.as_deref()).filter(|name| {
        repo.resolve_reference_from_short_name(name)
            .and_then(|reference| reference.peel_to_commit())
            .is_ok_and(|named| named.id() == merged.id())
    }))
}

/// A stashed local change, a rename or a missing operation ref can leave a side readable
/// with no revision to display, so only a commit whose tree holds this side's blob is
/// named.
fn supplies(commit: &Commit<'_>, side: &IndexEntry) -> Result<bool, TrunkError> {
    let Ok(path) = std::str::from_utf8(&side.path) else {
        return Ok(false);
    };

    let entry = tree_entry::at(&commit.tree()?, Path::new(path))?;

    Ok(entry.is_some_and(|entry| entry.id() == side.id))
}

pub(super) fn is_whole_side<'a>(regions: impl Iterator<Item = &'a [String]>, text: &str) -> bool {
    regions.flatten().map(String::as_str).eq(text.split('\n'))
}
