//! The pull safety copy: a stash entry of the user's tracked changes, saved before git
//! runs a pull and kept only when the pull leaves the repository mid-operation.

use crate::error::TrunkError;
use crate::mid_operation::has_unmerged_paths;
use crate::stash;
use crate::status::has_tracked_changes;

pub const MESSAGE: &str = "Trunk: changes before pull";

const FALLBACK_NAME: &str = "Trunk";
const FALLBACK_EMAIL: &str = "trunk@localhost";

/// What leaves a repository mid-operation after a pull.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Markers {
    pub rebase: bool,
    pub merge: bool,
    pub merge_autostash: bool,
    pub conflicted: bool,
}

impl Markers {
    /// A rebase is read from its directory alone, never from a file inside it: a pull
    /// killed after git took its autostash leaves `rebase-merge` holding only
    /// `autostash`.
    ///
    /// # Errors
    ///
    /// Returns the git error when the status walk fails.
    pub(crate) fn read(repo: &git2::Repository) -> Result<Self, TrunkError> {
        let git_dir = repo.path();
        Ok(Self {
            rebase: git_dir.join("rebase-merge").is_dir() || git_dir.join("rebase-apply").is_dir(),
            merge: git_dir.join("MERGE_HEAD").exists(),
            merge_autostash: git_dir.join("MERGE_AUTOSTASH").exists(),
            conflicted: has_unmerged_paths(repo)?,
        })
    }

    /// Whether `after` holds a marker this reading did not.
    #[must_use]
    pub(crate) const fn gained_in(self, after: Self) -> bool {
        (after.rebase && !self.rebase)
            || (after.merge && !self.merge)
            || (after.merge_autostash && !self.merge_autostash)
            || (after.conflicted && !self.conflicted)
    }
}

/// A copy saved before a pull, with the markers the repository held at that moment.
#[derive(Debug)]
pub struct PullSafetyCopy {
    oid: git2::Oid,
    before: Markers,
}

impl PullSafetyCopy {
    /// Saves the copy when tracked files differ from HEAD and nothing is conflicted,
    /// and returns `None` when there is nothing to guard. `KEEP_ALL` leaves the index
    /// and the working tree as they were, so git starts from the tree the user had.
    ///
    /// # Errors
    ///
    /// Returns the git error when the tree cannot be read or the entry cannot be
    /// written. The caller then runs the pull without a copy, as git alone would.
    pub fn save(repo: &mut git2::Repository) -> Result<Option<Self>, TrunkError> {
        if !has_tracked_changes(repo)? {
            return Ok(None);
        }

        let before = Markers::read(repo)?;
        if before.conflicted {
            return Ok(None);
        }

        let signature = copy_signature(repo.signature())?;
        let oid = repo.stash_save(&signature, MESSAGE, Some(git2::StashFlags::KEEP_ALL))?;
        Ok(Some(Self { oid, before }))
    }

    /// Whether the copy stays in the stash list: it does when the pull left behind a
    /// marker it did not find, and is dropped by oid otherwise. A copy whose fate
    /// cannot be read, or whose drop fails, stays, since a spare entry costs the user
    /// one drop and a lost one costs their work.
    pub fn settle(self, repo: &mut git2::Repository) -> bool {
        let gained = Markers::read(repo).map_or(true, |after| self.before.gained_in(after));
        if gained {
            return true;
        }

        let Ok(position) = stash::position(repo, self.oid.into()) else {
            return true;
        };
        let Some(position) = position else {
            return false;
        };
        repo.stash_drop(position).is_err()
    }
}

/// The repository's identity, or the fixed one when none is configured, since git's
/// own autostash derives one there and the copy must guard that pull too.
fn copy_signature(
    configured: Result<git2::Signature<'static>, git2::Error>,
) -> Result<git2::Signature<'static>, git2::Error> {
    match configured {
        Err(error) if error.code() == git2::ErrorCode::NotFound => {
            git2::Signature::now(FALLBACK_NAME, FALLBACK_EMAIL)
        }
        other => other,
    }
}

#[cfg(test)]
mod tests;
