use std::collections::HashMap;

use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};

const MAX_HASHES: usize = 128;
const SHORTEST_HASH: usize = 4;

/// # Errors
///
/// Returns the git error when `name` does not resolve or does not lead to a commit.
pub fn commit_named(repo: &git2::Repository, name: &str) -> Result<CommitId, TrunkError> {
    let commit = repo.revparse_single(name)?.peel_to_commit()?;

    Ok(commit.id().into())
}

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
        if hash.len() < SHORTEST_HASH {
            continue;
        }

        let Ok(prefix) = git2::Oid::from_str(hash) else {
            continue;
        };

        let object = odb
            .exists_prefix(prefix, hash.len())
            .and_then(|oid| odb.read_header(oid).map(|(_, kind)| (oid, kind)));
        match object {
            Ok((oid, git2::ObjectType::Commit)) => {
                resolved.insert(hash.clone(), oid.into());
            }
            Ok(_) => {}
            Err(error)
                if matches!(
                    error.code(),
                    git2::ErrorCode::NotFound | git2::ErrorCode::Ambiguous
                ) => {}
            Err(error) => eprintln!("could not resolve commit hash {hash}: {error}"),
        }
    }

    Ok(resolved)
}

#[cfg(test)]
mod tests;
