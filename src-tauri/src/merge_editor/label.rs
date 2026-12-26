use std::path::Path;

use git2::{Commit, IndexEntry, Repository};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::head;
use trunk_git::operation::in_progress::{OperationType, extract_merge_source};
use trunk_git::operation::prepared_message;
use trunk_git::operation_heads::{cherry_pick_head, merge_heads, rebase_head};
use trunk_git::tree_entry;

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
    let operation = OperationType::of(repo);
    let incoming = match operation {
        OperationType::Merge => only_merged_commit(repo)?,
        OperationType::CherryPick => cherry_pick_head(repo)?,
        OperationType::Rebase => rebase_head(repo)?,
        OperationType::Revert | OperationType::None => None,
    };
    let Some(commit) = incoming else {
        return Ok(None);
    };

    if !supplies(&commit, side)? {
        return Ok(None);
    }

    let id = CommitId::from(commit.id()).short();

    Ok(Some(match operation {
        OperationType::Merge => merged_name(repo, &commit)?.unwrap_or(id),
        OperationType::Rebase => format!("Replaying {id}"),
        OperationType::CherryPick | OperationType::Revert | OperationType::None => id,
    }))
}

/// None for an octopus merge, whose index does not say which of its commits provided a
/// side.
fn only_merged_commit(repo: &Repository) -> Result<Option<Commit<'_>>, TrunkError> {
    match merge_heads(repo)?.as_slice() {
        [merged] => Ok(Some(repo.find_commit(merged.oid())?)),
        _ => Ok(None),
    }
}

/// What git's own merge message calls `merged`, where that name still leads to it.
fn merged_name(repo: &Repository, merged: &Commit<'_>) -> Result<Option<String>, TrunkError> {
    let message = prepared_message::read(repo)?;

    Ok(extract_merge_source(message.as_deref()).filter(|name| {
        repo.resolve_reference_from_short_name(name)
            .and_then(|reference| reference.peel_to_commit())
            .is_ok_and(|named| named.id() == merged.id())
    }))
}

/// Only name a revision when its tree supplies this side's actual index blob.
/// A stashed local change, a rename or a missing operation ref can leave the
/// side perfectly readable without a corresponding revision to display.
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
