//! The commits a shown file's history reads back from.

mod at_head;
mod below;

pub use at_head::at_head;
pub use below::commits_below;

use crate::error::TrunkError;
use crate::history_start::HistoryStart;
use crate::line_origin::{OriginOptions, Version, line_origins};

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
