//! Where each line of a shown file comes from, above the newest commit.

use crate::error::TrunkError;
use crate::history_start::HistoryStart;

mod changed_runs;
mod refusal;
mod version;

pub(crate) use changed_runs::{Hunk, hunks, line_count};
pub use refusal::{MAX_LINES, MAX_TEXT_BYTES, Refusal};
pub use version::{StartVersion, UncommittedChange, UncommittedVersion, Version};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginOptions {
    pub ignore_whitespace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineOrigin {
    Held { start: HistoryStart, line: u32 },
    Written(UncommittedChange),
}

/// Every line's origin, stored so a line costs two numbers whatever its path. Each
/// history start's commit and path are kept once and lines point at them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineOrigins {
    starts: Vec<HistoryStart>,
    lines: Vec<Origin>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Held { start: u32, line: u32 },
    Written(UncommittedChange),
}

impl LineOrigins {
    #[must_use]
    pub const fn len(&self) -> usize {
        self.lines.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Each line's origin, first line first.
    pub fn iter(&self) -> impl Iterator<Item = LineOrigin> + '_ {
        self.lines.iter().map(|origin| match *origin {
            Origin::Held { start, line } => LineOrigin::Held {
                start: self.starts[start as usize].clone(),
                line,
            },
            Origin::Written(change) => LineOrigin::Written(change),
        })
    }

    /// Each history start that holds a line, in the order the lines first reach it.
    pub(crate) fn into_holding(self) -> Vec<HistoryStart> {
        let mut starts: Vec<Option<HistoryStart>> = self.starts.into_iter().map(Some).collect();

        self.lines
            .iter()
            .filter_map(|origin| match origin {
                Origin::Held { start, .. } => starts[*start as usize].take(),
                Origin::Written(_) => None,
            })
            .collect()
    }
}

/// Each line of `version`: held by its start, or, above one, by the first version
/// below that keeps it, or written by the version's own change when none does.
///
/// # Errors
///
/// Returns libgit2's error when a diff cannot be computed.
pub fn line_origins(version: &Version, options: OriginOptions) -> Result<LineOrigins, TrunkError> {
    match version {
        Version::Start(version) => Ok(LineOrigins {
            starts: vec![version.start.clone()],
            lines: (1..=line_count(&version.text))
                .map(|line| Origin::Held { start: 0, line })
                .collect(),
        }),
        Version::Uncommitted(version) => uncommitted_origins(version, options),
    }
}

fn uncommitted_origins(
    version: &UncommittedVersion,
    options: OriginOptions,
) -> Result<LineOrigins, TrunkError> {
    let mut starts = Vec::new();
    let mut lines: Vec<Option<Origin>> = vec![None; line_count(&version.text) as usize];

    for below in &version.below {
        let kept = kept_lines(below.text(), &version.text, options)?;
        let below_origins = line_origins(below, options)?;
        let shift = u32::try_from(starts.len()).unwrap_or(u32::MAX);
        starts.extend(below_origins.starts);
        for (origin, kept_as) in lines.iter_mut().zip(kept) {
            if let (None, Some(line)) = (&origin, kept_as) {
                *origin = Some(match below_origins.lines[line as usize - 1] {
                    Origin::Held { start, line } => Origin::Held {
                        start: start + shift,
                        line,
                    },
                    written @ Origin::Written(_) => written,
                });
            }
        }
    }

    Ok(LineOrigins {
        starts,
        lines: lines
            .into_iter()
            .map(|origin| origin.unwrap_or(Origin::Written(version.change)))
            .collect(),
    })
}

/// For each line of `new`, the line of `old` it keeps, or `None` where the diff
/// adds it.
fn kept_lines(
    old: &[u8],
    new: &[u8],
    options: OriginOptions,
) -> Result<Vec<Option<u32>>, TrunkError> {
    let hunks = hunks(old, new, options)?;

    let new_count = line_count(new);
    let mut kept = Vec::with_capacity(new_count as usize);
    let mut old_line = 1;
    let mut new_line = 1;
    for hunk in &hunks {
        while new_line < hunk.new_first() {
            kept.push(Some(old_line));
            old_line += 1;
            new_line += 1;
        }
        for _ in 0..hunk.new_lines {
            kept.push(None);
            new_line += 1;
        }
        old_line = hunk.old_first() + hunk.old_lines;
    }
    while new_line <= new_count {
        kept.push(Some(old_line));
        old_line += 1;
        new_line += 1;
    }

    Ok(kept)
}

#[cfg(test)]
mod tests;
