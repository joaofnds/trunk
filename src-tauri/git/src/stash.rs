mod apply;
mod removal;
mod save;
mod stashed_work;

use std::path::PathBuf;

use git2::Repository;

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_path::git_path;
use crate::mid_operation::has_unmerged_paths;
use crate::status::ChangedFile;
use crate::write_gate;
use apply::apply_keeping_staged;

pub(crate) use removal::remove;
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
    pub parent_oid: Option<CommitId>,
}

impl Stash {
    #[must_use]
    pub fn label(&self) -> String {
        format!("stash@{{{}}}", self.index)
    }
}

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

/// # Errors
///
/// Returns the git error when the stash list cannot be read.
pub fn is_listed(repo: &mut Repository, oid: CommitId) -> Result<bool, git2::Error> {
    let mut found = false;
    repo.stash_foreach(|_, _, listed| {
        found = *listed == oid.oid();
        !found
    })?;

    Ok(found)
}

/// # Errors
///
/// Returns `stash_not_found` when `oid` is no longer in the stash list, `conflict_state`
/// when the apply conflicts, and the git error otherwise.
pub fn pop(repo: &mut Repository, oid: CommitId) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        // Apply and drop separately rather than `stash_pop`: git2's pop drops the entry
        // even when it applied with conflicts, leaving the user's stashed work nowhere
        // once they clear the conflict markers. Real `git stash pop` keeps it, and so
        // does this.
        apply_keeping_staged(repo, oid)?;
        if has_unmerged_paths(repo)? {
            return Err(TrunkError::new(Code::ConflictState, POP_CONFLICT_MESSAGE));
        }

        // Another git may have dropped it while it was applied.
        remove(repo, oid)?;
        Ok(())
    })
}

/// # Errors
///
/// Returns `stash_not_found` when `oid` is no longer in the stash list, `conflict_state`
/// when the apply conflicts, and the git error otherwise.
pub fn apply(repo: &mut Repository, oid: CommitId) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        apply_keeping_staged(repo, oid)?;
        if has_unmerged_paths(repo)? {
            return Err(TrunkError::new(Code::ConflictState, APPLY_CONFLICT_MESSAGE));
        }

        Ok(())
    })
}

/// # Errors
///
/// Returns `stash_not_found` when `oid` is no longer in the stash list, and the git error
/// when the drop fails.
pub fn drop(repo: &mut Repository, oid: CommitId) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        if remove(repo, oid)? {
            Ok(())
        } else {
            Err(no_longer_listed())
        }
    })
}

fn no_longer_listed() -> TrunkError {
    TrunkError::new(
        Code::StashNotFound,
        "That stash is no longer in this repository. It was applied or dropped elsewhere.",
    )
}

fn would_overwrite(paths: &[String]) -> TrunkError {
    TrunkError::new(
        Code::StashOverwritesChanges,
        format!(
            "Applying this stash would overwrite {}. Commit, stash or move what is there, then try again.",
            paths.join(", ")
        ),
    )
}

fn paths_of(files: &[ChangedFile]) -> Result<Vec<PathBuf>, TrunkError> {
    files
        .iter()
        .map(|file| Ok(git_path(file.path.as_bytes())?.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests;
