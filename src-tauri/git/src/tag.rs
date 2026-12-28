use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use crate::refs;
use crate::tag_name::TagName;

/// # Errors
///
/// Returns `tag_exists` when the name is taken, and the git error when `oid` is missing or
/// the signature is unset.
pub fn create(
    repo: &git2::Repository,
    oid: CommitId,
    name: &TagName,
    message: &str,
) -> Result<(), TrunkError> {
    if refs::exists(repo, &name.ref_name())? {
        return Err(TrunkError::new(
            Code::TagExists,
            format!("A tag named '{name}' already exists"),
        ));
    }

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

#[cfg(test)]
mod tests;
