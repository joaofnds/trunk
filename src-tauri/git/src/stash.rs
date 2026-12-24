//! The stash: the entries git keeps in the log of `refs/stash`, and saving, applying and
//! dropping one.

mod apply;
mod save;

use std::path::{Path, PathBuf};

use git2::{Diff, Repository};

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::mid_operation::has_unmerged_paths;
use crate::write_gate;
use apply::apply_keeping_staged;

pub use save::save_staged;

/// Kept apart: only pop can leave an entry behind, so only pop's message may say so.
const POP_CONFLICT_MESSAGE: &str = "Stash applied with conflicts. Resolve conflicts before continuing. Note: stash was NOT removed.";
const APPLY_CONFLICT_MESSAGE: &str =
    "Stash applied with conflicts. Resolve conflicts before continuing";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stash {
    pub index: usize,
    pub message: String,
    pub oid: CommitId,
    /// The commit the stash was made on.
    pub parent_oid: Option<CommitId>,
}

impl Stash {
    /// The name git gives it now, `stash@{0}` for the newest.
    #[must_use]
    pub fn label(&self) -> String {
        format!("stash@{{{}}}", self.index)
    }
}

/// Every stash, newest first.
///
/// # Errors
///
/// Returns the git error when the stash list cannot be read.
pub fn list(repo: &mut Repository) -> Result<Vec<Stash>, TrunkError> {
    let mut found = Vec::new();
    repo.stash_foreach(|index, message, oid| {
        found.push((index, message.to_owned(), *oid));
        true
    })?;

    let stashes = found
        .into_iter()
        .map(|(index, message, oid)| Stash {
            index,
            message,
            oid: oid.into(),
            parent_oid: repo
                .find_commit(oid)
                .and_then(|commit| commit.parent_id(0))
                .ok()
                .map(CommitId::from),
        })
        .collect();

    Ok(stashes)
}

/// Where the stash `oid` sits in the stash list now, or `None` when it is gone.
///
/// # Errors
///
/// Returns the git error when the stash list cannot be read.
pub fn position(repo: &mut Repository, oid: CommitId) -> Result<Option<usize>, git2::Error> {
    let mut found = None;
    repo.stash_foreach(|index, _, listed| {
        if *listed == oid.oid() {
            found = Some(index);
            return false;
        }

        true
    })?;

    Ok(found)
}

/// Apply a stash and drop it, keeping it when the apply conflicts.
///
/// # Errors
///
/// Returns `stash_not_found` when `oid` is no longer in the stash list, `conflict_state`
/// when the apply conflicts, and the git error otherwise.
pub fn pop(repo: &mut Repository, oid: CommitId) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        let position = current_position(repo, oid)?;
        // Apply and drop separately rather than `stash_pop`: git2's pop drops the entry
        // even when it applied with conflicts, leaving the user's stashed work nowhere
        // once they clear the conflict markers. Real `git stash pop` keeps it, and so
        // does this.
        apply_keeping_staged(repo, oid, position)?;
        if has_unmerged_paths(repo)? {
            return Err(TrunkError::new(Code::ConflictState, POP_CONFLICT_MESSAGE));
        }

        drop_applied(repo, oid)
    })
}

/// Every linked worktree and every other git shares the stash list, and one of them may
/// have saved or dropped a stash since this one was found, so it is found again.
fn drop_applied(repo: &mut Repository, oid: CommitId) -> Result<(), TrunkError> {
    if let Some(position) = position(repo, oid)? {
        repo.stash_drop(position)?;
    }

    Ok(())
}

/// Apply a stash, leaving it in the stash list.
///
/// # Errors
///
/// Returns `stash_not_found` when `oid` is no longer in the stash list, `conflict_state`
/// when the apply conflicts, and the git error otherwise.
pub fn apply(repo: &mut Repository, oid: CommitId) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        let position = current_position(repo, oid)?;
        apply_keeping_staged(repo, oid, position)?;
        if has_unmerged_paths(repo)? {
            return Err(TrunkError::new(Code::ConflictState, APPLY_CONFLICT_MESSAGE));
        }

        Ok(())
    })
}

/// Drop a stash without applying it.
///
/// # Errors
///
/// Returns `stash_not_found` when `oid` is no longer in the stash list, and the git error
/// when the drop fails.
pub fn drop(repo: &mut Repository, oid: CommitId) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        let position = current_position(repo, oid)?;

        Ok(repo.stash_drop(position)?)
    })
}

/// `stash@{n}` is a position in a stack that a second window, a terminal or another tab
/// can renumber, so it is found again from the stash's commit each time.
fn current_position(repo: &mut Repository, oid: CommitId) -> Result<usize, TrunkError> {
    position(repo, oid)?.ok_or_else(|| {
        TrunkError::new(
            Code::StashNotFound,
            "That stash is no longer in this repository. It was applied or dropped elsewhere.",
        )
    })
}

fn changed_paths(diff: &Diff<'_>) -> Vec<PathBuf> {
    diff.deltas()
        .filter_map(|delta| delta.new_file().path().map(Path::to_path_buf))
        .collect()
}

#[cfg(test)]
mod tests;
