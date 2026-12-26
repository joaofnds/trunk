mod binary;
mod chain;
pub mod starts;
#[cfg(test)]
pub(crate) mod test_sides;
pub(crate) mod under_index;

use git2::{Oid, Repository};

use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::line_origin::{MAX_LINES, MAX_TEXT_BYTES, Refusal, Version, line_count};
use binary::is_binary_in_the_views;
use chain::{Chains, Stop};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownFile {
    Commit(Oid),
    Head,
    Index,
    WorkingTree,
    Stash(Oid),
    Snapshot(Oid),
}

/// Refuses a path that is not UTF-8, whose lines Trunk does not follow.
///
/// # Errors
///
/// When the side has no file at `path`, or libgit2 or the file system fails.
pub fn version_of(
    repo: &Repository,
    shown: ShownFile,
    path: &GitPath,
) -> Result<Result<Version, Refusal>, TrunkError> {
    let Some(path) = path.as_text() else {
        return Ok(Err(Refusal::PathNotUtf8));
    };

    version_within(
        repo,
        shown,
        path,
        Limits {
            bytes: MAX_TEXT_BYTES,
            lines: MAX_LINES,
        },
    )
}

#[derive(Debug, Clone, Copy)]
struct Limits {
    bytes: u64,
    lines: u32,
}

fn version_within(
    repo: &Repository,
    shown: ShownFile,
    path: &str,
    limits: Limits,
) -> Result<Result<Version, Refusal>, TrunkError> {
    let chains = Chains {
        repo,
        limit: limits.bytes,
    };
    settled(
        chains
            .shown(shown, path)
            .and_then(|version| followable(repo, path, version, &limits)),
    )
}

fn followable(
    repo: &Repository,
    path: &str,
    version: Version,
    limits: &Limits,
) -> Result<Version, Stop> {
    if is_binary_in_the_views(repo, path, &version)? {
        return Err(Stop::Refused(Refusal::Binary));
    }

    if version.any(&|text| line_count(text) > limits.lines) {
        return Err(Stop::Refused(Refusal::TooLarge));
    }

    Ok(version)
}

fn settled<T>(built: Result<T, Stop>) -> Result<Result<T, Refusal>, TrunkError> {
    match built {
        Ok(built) => Ok(Ok(built)),
        Err(Stop::Refused(refusal)) => Ok(Err(refusal)),
        Err(Stop::Failed(error)) => Err(error),
    }
}

#[cfg(test)]
mod tests;
