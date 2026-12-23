//! Making and deleting a tag.

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::tag_name::TagName;

/// Create an annotated tag on a commit, saying the tag's own name when `message` is blank.
///
/// # Errors
///
/// Returns the git error when `oid` is missing, the signature is unset, or the tag name is
/// taken.
pub fn create(
    repo: &git2::Repository,
    oid: CommitId,
    name: &TagName,
    message: &str,
) -> Result<(), TrunkError> {
    let commit = repo.find_object(oid.oid(), Some(git2::ObjectType::Commit))?;
    let tagger = repo.signature()?;
    let message = if message.trim().is_empty() {
        name.as_str()
    } else {
        message
    };
    repo.tag(name.as_str(), &commit, &tagger, message, false)?;

    Ok(())
}

/// # Errors
///
/// Returns the git error when no such tag exists or it will not delete.
pub fn delete(repo: &git2::Repository, name: &TagName) -> Result<(), TrunkError> {
    repo.find_reference(&name.ref_name())?.delete()?;

    Ok(())
}
