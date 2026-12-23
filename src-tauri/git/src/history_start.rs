//! The commits a shown file's history reads back from.

mod at_head;
mod below;

pub use at_head::at_head;
pub use below::commits_below;

use crate::commit_id::CommitId;
use crate::error::TrunkError;
use crate::line_origin::{OriginOptions, Version, line_origins};

/// A commit a shown file's history reads back from, with the path the file has there
/// as git holds it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HistoryStart {
    pub commit: CommitId,
    pub path: Vec<u8>,
}

impl HistoryStart {
    #[must_use]
    pub fn new(commit: impl Into<CommitId>, path: impl Into<Vec<u8>>) -> Self {
        Self {
            commit: commit.into(),
            path: path.into(),
        }
    }
}

/// The history starts File history follows for `version`: each start that holds
/// one of its lines, or, where none does, each start below it.
///
/// # Errors
///
/// Returns libgit2's error when a diff cannot be computed.
pub fn file_history_starts(version: &Version) -> Result<Vec<HistoryStart>, TrunkError> {
    let exact = OriginOptions {
        ignore_whitespace: false,
    };
    let holding = line_origins(version, exact)?.into_holding();
    if !holding.is_empty() {
        return Ok(holding);
    }

    let mut below = Vec::new();
    starts_below(version, &mut below);
    Ok(below)
}

fn starts_below(version: &Version, starts: &mut Vec<HistoryStart>) {
    match version {
        Version::Start(version) => starts.push(version.start.clone()),
        Version::Uncommitted(version) => {
            for below in &version.below {
                starts_below(below, starts);
            }
        }
    }
}

#[cfg(test)]
mod tests;
