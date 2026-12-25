//! The commits git records while a merge, a cherry-pick, a revert or a rebase waits.

use git2::Repository;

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
pub fn merge_heads(repo: &Repository) -> Result<Vec<CommitId>, TrunkError> {
    let recorded = git_file::read(&repo.path().join("MERGE_HEAD"))?.unwrap_or_default();

    String::from_utf8_lossy(&recorded)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::parse)
        .collect()
}

/// The commit `name` records, such as `CHERRY_PICK_HEAD`, or none when git records none
/// there.
///
/// # Errors
///
/// Returns the git error when the ref or its commit will not read.
pub fn recorded<'r>(
    repo: &'r Repository,
    name: &str,
) -> Result<Option<git2::Commit<'r>>, TrunkError> {
    match repo.refname_to_id(name) {
        Ok(oid) => Ok(Some(repo.find_commit(oid)?)),
        Err(absent) if absent.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(unreadable) => Err(unreadable.into()),
    }
}

#[cfg(test)]
mod tests;
