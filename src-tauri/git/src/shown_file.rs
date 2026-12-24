//! The version a view's side shows, with the chain of versions below it.
//!
//! The line origin walks the chain. Each step is a diff a view draws: the index over
//! HEAD and each `MERGE_HEAD`, the working tree over the index, a stash over its
//! base, a review snapshot over its parent.

mod binary;
mod chain;
pub mod starts;
#[cfg(test)]
pub(crate) mod test_sides;
pub(crate) mod under_index;

use git2::{Oid, Repository};

use crate::error::TrunkError;
use crate::line_origin::{MAX_LINES, MAX_TEXT_BYTES, Refusal, Version, line_count};
use binary::is_binary_in_the_views;
use chain::{Chains, Stop};

/// What one side of a view displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownFile {
    Commit(Oid),
    Head,
    Index,
    WorkingTree,
    Stash(Oid),
    Snapshot(Oid),
}

/// The version `shown` displays at `path`, with every version below it, or why its
/// lines have no origin Trunk can name.
///
/// # Errors
///
/// When the side has no file at `path`, or libgit2 or the file system fails.
pub fn version_of(
    repo: &Repository,
    shown: ShownFile,
    path: &str,
) -> Result<Result<Version, Refusal>, TrunkError> {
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

/// The largest version the line origin reads, in bytes and in lines.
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

/// `version`, or why the views draw no lines of it.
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
