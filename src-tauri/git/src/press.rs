mod indexed_diff;
mod walk;

use std::ops::RangeInclusive;

use crate::error::{Code, TrunkError};
use crate::history_start::HistoryStart;
use crate::line_origin::{OriginOptions, UncommittedChange, Version};
use walk::{Carried, Walk};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    pub steps: Vec<PressStep>,
    pub starts: Vec<PressStart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressStep {
    pub change: UncommittedChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressStart {
    pub start: HistoryStart,
    /// The block of lines followed there, from the first line held or replaced to
    /// the last, so a selection is followed as one block, as it is outside a
    /// merge. None where the walk reached the start only between two lines, as
    /// for a line typed into an unchanged file.
    pub lines: Option<RangeInclusive<u32>>,
}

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

#[cfg(test)]
mod tests;
