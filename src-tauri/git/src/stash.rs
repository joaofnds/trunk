mod apply;
mod removal;
mod save;
mod stashed_work;

use std::path::PathBuf;

use git2::{Commit, Reflog, ReflogEntry, Repository};

use crate::commit;
use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::git_path::git_path;
use crate::operation::conflict_stop::{ConflictStop, Outcome, StoppedOperation};
use crate::operation::mid_operation::has_unmerged_paths;
use crate::status::ChangedFile;
use crate::write_gate;
use apply::apply_keeping_staged;

pub(crate) use removal::remove;
pub use save::save_staged;

const LIST: &str = "refs/stash";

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
    let Some(entries) = entries(repo)? else {
        return Ok(Vec::new());
    };

    let stashes = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let commit = repo.find_commit(entry.id_new()).ok();

            Stash {
                index,
                message: message(&entry, commit.as_ref()),
                oid: entry.id_new().into(),
                parent_oid: commit
                    .and_then(|commit| commit.parent_id(0).ok())
                    .map(CommitId::from),
            }
        })
        .collect();

    Ok(stashes)
}

/// An empty message reads as none, and one that is not UTF-8 stays in the list as it was
/// typed, while the stash's commit holds it converted.
fn message(entry: &ReflogEntry<'_>, commit: Option<&Commit<'_>>) -> String {
    if let Ok(Some(stored)) = entry.message() {
        return stored.to_owned();
    }

    commit.map_or_else(
        || String::from_utf8_lossy(entry.message_bytes().unwrap_or_default()).into_owned(),
        commit::summary,
    )
}

fn entries(repo: &Repository) -> Result<Option<Reflog>, git2::Error> {
    if newest(repo)?.is_none() {
        return Ok(None);
    }

    repo.reflog(LIST).map(Some)
}

/// # Errors
///
/// Returns the git error when the stash list cannot be read.
pub(crate) fn newest(repo: &Repository) -> Result<Option<CommitId>, git2::Error> {
    match repo.refname_to_id(LIST) {
        Ok(oid) => Ok(Some(oid.into())),
        Err(empty) if empty.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(unreadable) => Err(unreadable),
    }
}

/// # Errors
///
/// Returns the git error when the stash list cannot be read.
pub fn is_listed(repo: &mut Repository, oid: CommitId) -> Result<bool, git2::Error> {
    let entries = entries(repo)?;

    Ok(entries.is_some_and(|entries| entries.iter().any(|entry| entry.id_new() == oid.oid())))
}

/// # Errors
///
/// Returns `stash_not_found` when `oid` is no longer in the stash list,
/// `stash_overlaps_staged` or `stash_overwrites_changes` when it changes a file the user has
/// changed, `unresolved_conflicts` while another conflict waits, and the git error
/// otherwise.
pub fn pop(repo: &mut Repository, oid: CommitId) -> Result<Outcome, TrunkError> {
    write_gate::hold(repo, |repo| {
        // Apply and drop separately rather than `stash_pop`: git2's pop drops the entry
        // even when it applied with conflicts, leaving the user's stashed work nowhere
        // once they clear the conflict markers. Real `git stash pop` keeps it, and so
        // does this.
        let outcome = bring_back(repo, oid)?;
        if outcome == Outcome::Landed {
            // Another git may have dropped it while it was applied.
            remove(repo, oid)?;
        }

        Ok(outcome)
    })
}

/// # Errors
///
/// Refuses as [`pop`] does.
pub fn apply(repo: &mut Repository, oid: CommitId) -> Result<Outcome, TrunkError> {
    write_gate::hold(repo, |repo| bring_back(repo, oid))
}

fn bring_back(repo: &mut Repository, oid: CommitId) -> Result<Outcome, TrunkError> {
    apply_keeping_staged(repo, oid)?;
    if !has_unmerged_paths(repo)? {
        return Ok(Outcome::Landed);
    }

    Ok(Outcome::Stopped(ConflictStop {
        operation: StoppedOperation::Stash,
        commit: oid,
    }))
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
