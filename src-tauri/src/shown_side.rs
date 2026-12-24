use std::path::Path;

use git2::Oid;
use trunk_git::blob_reader::RevSpec;
use trunk_git::error::{Code, TrunkError};
use trunk_git::shown_file::ShownFile;
use trunk_git::stash;
use trunk_review::reviewdb::minted::Provenance;

/// What one side of a view names: a file Trunk knows the kind of, or a commit that
/// may be a stash or a review's snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Shown(ShownFile),
    Commit(Oid),
}

impl TryFrom<RevSpec> for Side {
    type Error = TrunkError;

    /// # Errors
    ///
    /// Returns `blame_rev` for a side that shows no file.
    fn try_from(side: RevSpec) -> Result<Self, Self::Error> {
        match side {
            RevSpec::Head => Ok(Self::Shown(ShownFile::Head)),
            RevSpec::Index => Ok(Self::Shown(ShownFile::Index)),
            RevSpec::WorkingTree => Ok(Self::Shown(ShownFile::WorkingTree)),
            RevSpec::Commit { oid } => Ok(Self::Commit(oid.oid())),
            RevSpec::Empty => Err(TrunkError::new(
                Code::BlameRev,
                "This side of the view shows no file.",
            )),
        }
    }
}

/// What a view's commit side shows: a stash, a review's snapshot by its
/// `provenance` in the review store, or a commit.
///
/// # Errors
///
/// Returns the git error when the repository will not open, the stash list will
/// not read, or `oid` names no commit.
pub(crate) fn shown_commit(
    dir: &Path,
    oid: Oid,
    provenance: Provenance,
) -> Result<ShownFile, TrunkError> {
    let mut repo = git2::Repository::open(dir)?;
    if stash::position(&mut repo, oid.into())?.is_some() {
        return Ok(ShownFile::Stash(oid));
    }

    let commit = repo.find_commit(oid)?;

    Ok(if provenance.names_a_snapshot(&commit) {
        ShownFile::Snapshot(oid)
    } else {
        ShownFile::Commit(oid)
    })
}

#[cfg(test)]
mod tests;
