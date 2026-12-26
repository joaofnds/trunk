use git2::{Commit, Repository};

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::git_file;

/// The commits being merged into HEAD, which is more than one for an octopus merge and
/// none when no merge waits.
///
/// libgit2 reads `MERGE_HEAD` only through a mutable repository.
///
/// # Errors
///
/// Returns `io_error` when the file will not read, and `invalid_oid` when a line of it
/// names no commit.
pub(crate) fn merge_heads(repo: &Repository) -> Result<Vec<CommitId>, TrunkError> {
    let recorded = git_file::read(&repo.path().join("MERGE_HEAD"))?.unwrap_or_default();

    String::from_utf8_lossy(&recorded)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::parse)
        .collect()
}

/// # Errors
///
/// Returns the git error when the ref or its commit will not read.
pub(crate) fn cherry_pick_head(repo: &Repository) -> Result<Option<Commit<'_>>, TrunkError> {
    recorded(repo, "CHERRY_PICK_HEAD")
}

/// # Errors
///
/// Returns the git error when the ref or its commit will not read.
pub(crate) fn revert_head(repo: &Repository) -> Result<Option<Commit<'_>>, TrunkError> {
    recorded(repo, "REVERT_HEAD")
}

/// # Errors
///
/// Returns the git error when the ref or its commit will not read.
pub(crate) fn rebase_head(repo: &Repository) -> Result<Option<Commit<'_>>, TrunkError> {
    recorded(repo, "REBASE_HEAD")
}

fn recorded<'r>(repo: &'r Repository, name: &str) -> Result<Option<Commit<'r>>, TrunkError> {
    match repo.refname_to_id(name) {
        Ok(oid) => Ok(Some(repo.find_commit(oid)?)),
        Err(absent) if absent.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(unreadable) => Err(unreadable.into()),
    }
}

#[cfg(test)]
mod tests;
