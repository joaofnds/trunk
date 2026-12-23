//! Finding the commits that names and shortened ids stand for.

use std::collections::HashMap;

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};

const MAX_HASHES: usize = 128;

/// The commit `name` resolves to, through an annotated tag when it names one.
///
/// # Errors
///
/// Returns the git error when `name` does not resolve or does not lead to a commit.
pub fn commit_named(repo: &git2::Repository, name: &str) -> Result<CommitId, TrunkError> {
    let commit = repo.revparse_single(name)?.peel_to_commit()?;

    Ok(commit.id().into())
}

/// The commits that `hashes`, whole ids or their first characters, name in this repository.
/// A hash that names none, or more than one, is left out.
///
/// # Errors
///
/// Returns `too_many_hashes` for an oversized batch, and the git error when the object
/// database cannot be opened.
pub fn commit_hashes(
    repo: &git2::Repository,
    hashes: &[String],
) -> Result<HashMap<String, CommitId>, TrunkError> {
    if hashes.len() > MAX_HASHES {
        return Err(TrunkError::new(
            Code::TooManyHashes,
            format!("Resolve at most {MAX_HASHES} commit hashes per request"),
        ));
    }

    let odb = repo.odb()?;
    let mut resolved = HashMap::new();
    for hash in hashes {
        if hash.len() < 4 {
            continue;
        }
        let Ok(prefix) = git2::Oid::from_str(hash) else {
            continue;
        };

        // Inspect the type without loading the contents of a matching blob or commit.
        let object = odb
            .exists_prefix(prefix, hash.len())
            .and_then(|oid| odb.read_header(oid).map(|(_, kind)| (oid, kind)));
        match object {
            Ok((oid, git2::ObjectType::Commit)) => {
                resolved.insert(hash.clone(), oid.into());
            }
            Ok(_) => {}
            Err(err)
                if matches!(
                    err.code(),
                    git2::ErrorCode::NotFound | git2::ErrorCode::Ambiguous
                ) => {}
            Err(err) => eprintln!("could not resolve commit hash {hash}: {err}"),
        }
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests;
