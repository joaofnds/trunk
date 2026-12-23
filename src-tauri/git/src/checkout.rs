//! Moving the working tree to another commit without losing uncommitted changes.

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::write_gate;

/// Detach HEAD onto a commit, carrying every uncommitted change the commit does not
/// touch, as a branch checkout does.
///
/// # Errors
///
/// Returns `dirty_workdir` when the checkout would overwrite an uncommitted change, and
/// the git error when `oid` is missing or the checkout fails.
pub fn commit(repo: &git2::Repository, oid: CommitId) -> Result<(), TrunkError> {
    let commit = repo.find_object(oid.oid(), Some(git2::ObjectType::Commit))?;

    safely(repo, &commit, || Ok(repo.set_head_detached(commit.id())?))
}

/// Write `target`'s tree over the index and working tree, keeping every uncommitted
/// change it does not touch, then run `point_head`. No other writer in this process
/// runs until HEAD names the tree the index holds. git2 writes nothing when it refuses
/// on a conflict.
pub(crate) fn safely(
    repo: &git2::Repository,
    target: &git2::Object<'_>,
    point_head: impl FnOnce() -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    write_gate::hold(repo, |repo| {
        repo.checkout_tree(target, Some(git2::build::CheckoutBuilder::new().safe()))
            .map_err(refusal)?;

        point_head()
    })
}

/// A safe checkout refuses with `Conflict` only when uncommitted work would be
/// overwritten, which the branch commands report as `dirty_workdir`.
fn refusal(e: git2::Error) -> TrunkError {
    if e.code() == git2::ErrorCode::Conflict {
        return TrunkError::new(
            Code::DirtyWorkdir,
            "Working tree has uncommitted changes that this checkout would overwrite",
        );
    }

    e.into()
}
