//! What HEAD names, with a branch that has no commit yet told apart from a HEAD that will
//! not read.

use crate::commit_id::CommitId;
use crate::error::TrunkError;

/// The branch HEAD is on, or HEAD itself when it is detached, or `None` on a branch with
/// no commit yet.
///
/// # Errors
///
/// Returns the git error when HEAD will not read.
pub fn reference(repo: &git2::Repository) -> Result<Option<git2::Reference<'_>>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(Some(head)),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// HEAD's commit, or `None` on a branch with no commit yet.
///
/// # Errors
///
/// Returns the git error when HEAD or its commit will not read.
pub fn commit(repo: &git2::Repository) -> Result<Option<git2::Commit<'_>>, TrunkError> {
    let Some(head) = reference(repo)? else {
        return Ok(None);
    };

    Ok(Some(head.peel_to_commit()?))
}

/// The id of HEAD's commit, or `None` on a branch with no commit yet.
///
/// # Errors
///
/// Returns the git error when HEAD or its commit will not read.
pub fn commit_id(repo: &git2::Repository) -> Result<Option<CommitId>, TrunkError> {
    Ok(commit(repo)?.map(|commit| commit.id().into()))
}

/// HEAD's tree, or `None` on a branch with no commit yet.
///
/// # Errors
///
/// Returns the git error when HEAD, its commit or the commit's tree will not read.
pub fn tree(repo: &git2::Repository) -> Result<Option<git2::Tree<'_>>, TrunkError> {
    let Some(commit) = commit(repo)? else {
        return Ok(None);
    };

    Ok(Some(commit.tree()?))
}

/// HEAD's commit, when it is still `expected`, the commit the user acted on.
///
/// An action that waited its turn behind another writer runs on whatever that
/// writer left, so an action aimed at HEAD itself checks here, under its hold,
/// that HEAD is still the commit the user saw.
///
/// # Errors
///
/// Returns the git error when HEAD will not read, a branch with no commit yet included,
/// which is not the same as HEAD having moved.
pub fn commit_if_still(
    repo: &git2::Repository,
    expected: CommitId,
) -> Result<Option<git2::Commit<'_>>, TrunkError> {
    let head = repo.head()?.peel_to_commit()?;

    Ok((head.id() == expected.oid()).then_some(head))
}

#[cfg(test)]
mod tests;
