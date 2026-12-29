use std::path::Path;

use git2::Repository;
use trunk_git::commit;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;

use crate::range::CommitRange;
use crate::reviewdb::commits::Member;
use crate::reviewdb::{Store, commits, reviews};

/// # Errors
///
/// Returns the git error when the repository or the commit will not read, and whatever
/// the store returns when the write fails.
pub fn add(store: &Store, repo_path: &Path, oid: CommitId, now: i64) -> Result<(), TrunkError> {
    let repo = Repository::open(repo_path)?;
    let subject = commit::find(&repo, oid.oid())?
        .as_ref()
        .map(commit::summary)
        .unwrap_or_default();

    seed_active(store, repo_path, &[Member { oid, subject }], now)
}

/// # Errors
///
/// Returns what [`CommitRange::commits`] returns for the range, the git error when the
/// repository or a commit will not read, and whatever the store returns when the write
/// fails.
pub fn add_range(
    store: &Store,
    repo_path: &Path,
    range: CommitRange,
    now: i64,
) -> Result<(), TrunkError> {
    let repo = Repository::open(repo_path)?;
    let members = range
        .commits(&repo)?
        .into_iter()
        .map(|oid| {
            Ok(Member {
                oid: oid.into(),
                subject: commit::summary(&repo.find_commit(oid)?),
            })
        })
        .collect::<Result<Vec<_>, TrunkError>>()?;

    seed_active(store, repo_path, &members, now)
}

/// # Errors
///
/// Returns whatever the store returns when the write fails.
pub fn remove(store: &Store, repo_path: &Path, oid: CommitId) -> Result<(), TrunkError> {
    store.write(|connection| {
        let Some(review_id) = reviews::active(connection, repo_path)? else {
            return Ok(());
        };

        commits::remove(connection, &review_id, oid)
    })
}

/// The review and its commits go in as one transaction, since a review left behind with
/// no commit could be neither sent nor explained.
fn seed_active(
    store: &Store,
    repo_path: &Path,
    members: &[Member],
    now: i64,
) -> Result<(), TrunkError> {
    store.write(|connection| {
        let review_id = reviews::ensure_active(connection, repo_path, now)?;

        commits::seed(connection, &review_id, members)
    })
}

#[cfg(test)]
mod tests;
