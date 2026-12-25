use std::path::Path;

use git2::{Commit, ErrorCode, IndexEntry, Repository, RepositoryState};
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use trunk_git::head;
use trunk_git::operation_heads::{merge_heads, recorded};

use crate::operation::in_progress::extract_merge_source;
use crate::operation::prepared_message;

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
    let state = repo.state();
    let incoming = match state {
        RepositoryState::Merge => only_merged_commit(repo)?,
        RepositoryState::CherryPick | RepositoryState::CherryPickSequence => {
            recorded(repo, "CHERRY_PICK_HEAD")?
        }
        RepositoryState::Rebase
        | RepositoryState::RebaseInteractive
        | RepositoryState::RebaseMerge => recorded(repo, "REBASE_HEAD")?,
        _ => None,
    };
    let Some(commit) = incoming else {
        return Ok(None);
    };
    if !supplies(&commit, side)? {
        return Ok(None);
    }

    let id = CommitId::from(commit.id()).short();

    Ok(Some(match state {
        RepositoryState::Merge => merged_name(repo, &commit)?.unwrap_or(id),
        RepositoryState::CherryPick | RepositoryState::CherryPickSequence => id,
        _ => format!("Replaying {id}"),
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

    match commit.tree()?.get_path(Path::new(path)) {
        Ok(entry) => Ok(entry.id() == side.id),
        Err(absent) if absent.code() == ErrorCode::NotFound => Ok(false),
        Err(unreadable) => Err(unreadable.into()),
    }
}

/// Whether `text` is all of the side whose lines `regions` holds, so the pane that shows
/// them shows that revision's file.
pub(super) fn is_whole_side<'a>(regions: impl Iterator<Item = &'a [String]>, text: &str) -> bool {
    regions.flatten().map(String::as_str).eq(text.split('\n'))
}
