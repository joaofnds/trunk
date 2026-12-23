//! What a press on shown lines reaches: the uncommitted changes that wrote or
//! replaced them, and the history starts their committed text stands on.

mod indexed_diff;
mod walk;

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use git2::Oid;

use crate::error::{Code, TrunkError};
use crate::line_origin::{LineOrigin, OriginOptions, UncommittedChange, Version, line_origins};
use walk::{Carried, Walk};

/// The walk from shown lines down to the commits below them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    /// Each uncommitted change the walk passed through a hunk of, the shown
    /// file's own change first.
    pub steps: Vec<PressStep>,
    /// Each history start the walk reached, in the order it reached them.
    pub starts: Vec<PressStart>,
}

/// An uncommitted change the walk passed through: one that wrote a pressed line, or
/// owns a hunk between two of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressStep {
    pub change: UncommittedChange,
}

/// A commit's file the walk reached, with the lines of it the press follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressStart {
    pub commit: Oid,
    pub path: String,
    /// The block of lines followed there, from the first line held or replaced to
    /// the last, so a selection is followed as one block, as it is outside a
    /// merge. None where the walk reached the start only between two lines, as
    /// for a line typed into an unchanged file.
    pub lines: Option<RangeInclusive<u32>>,
}

/// The press on `lines` of `version`, numbered from 1.
///
/// # Errors
///
/// Returns `invalid_range` when `lines` is no range of `version`'s lines, and
/// libgit2's error when a diff cannot be computed.
pub fn press(
    version: &Version,
    lines: RangeInclusive<u32>,
    options: OriginOptions,
) -> Result<Press, TrunkError> {
    let (first, last) = (*lines.start(), *lines.end());
    if first == 0 || first > last || last > version.line_count() {
        return Err(TrunkError::new(
            Code::InvalidRange,
            format!(
                "Lines {first} to {last} are no range of a file of {} lines.",
                version.line_count()
            ),
        ));
    }

    let mut walk = Walk::new(options);
    walk.visit(version, Carried::block(lines))?;

    Ok(walk.press())
}

/// The history starts File history follows for `version`: each start that holds
/// one of its lines, or, where none does, each start below it.
///
/// # Errors
///
/// Returns libgit2's error when a diff cannot be computed.
pub fn file_history_starts(version: &Version) -> Result<Vec<(Oid, String)>, TrunkError> {
    let exact = OriginOptions {
        ignore_whitespace: false,
    };
    let mut holding = Vec::new();
    for origin in line_origins(version, exact)?.iter() {
        if let LineOrigin::Held { commit, path, .. } = origin
            && !holding.contains(&(commit, path.clone()))
        {
            holding.push((commit, path));
        }
    }
    if !holding.is_empty() {
        return Ok(holding);
    }

    let mut below = Vec::new();
    starts_below(version, &mut below);
    Ok(below)
}

fn starts_below(version: &Version, starts: &mut Vec<(Oid, String)>) {
    match version {
        Version::Start(start) => starts.push((start.commit, start.path.clone())),
        Version::Uncommitted(version) => {
            for below in &version.below {
                starts_below(below, starts);
            }
        }
    }
}

/// The most ranges of lines one `git blame` run credits. Past it the ranges join into
/// one, since crediting lines no one asked for costs less than an argument list too
/// long to run.
pub const MAX_RANGES: usize = 256;

/// `lines` as the fewest ranges of consecutive lines, joined into one past
/// [`MAX_RANGES`].
#[must_use]
pub fn ranges(lines: &BTreeSet<u32>) -> Vec<RangeInclusive<u32>> {
    let mut ranges: Vec<RangeInclusive<u32>> = Vec::new();
    for &line in lines {
        match ranges.last_mut() {
            Some(last) if *last.end() + 1 == line => *last = *last.start()..=line,
            _ => ranges.push(line..=line),
        }
    }
    if ranges.len() > MAX_RANGES
        && let (Some(first), Some(last)) = (lines.first(), lines.last())
    {
        return std::iter::once(*first..=*last).collect();
    }

    ranges
}

#[cfg(test)]
mod tests;
