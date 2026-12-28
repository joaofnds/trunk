mod ancestor;
mod line_runs;
mod markers;
mod pieces;
mod side_slices;

pub use ancestor::{ShownConflict, marked_ancestor};
pub use line_runs::LineRun;
pub use pieces::{DEFAULT_MARKER_SIZE, holds_conflict};

use serde::Serialize;
use ts_rs::TS;

use line_runs::{Compared, changed_runs};
use pieces::{ConflictLines, Piece, Reading, Side, read, split_lines};
use side_slices::side_slices;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum MergeRegion {
    #[serde(rename_all = "camelCase")]
    Merged {
        ours_lines: Vec<String>,
        theirs_lines: Vec<String>,
        merged_lines: Vec<String>,
    },
    #[serde(rename_all = "camelCase")]
    Conflict {
        ours_lines: Vec<String>,
        theirs_lines: Vec<String>,
    },
}

impl MergeRegion {
    #[must_use]
    pub fn ours(&self) -> &[String] {
        match self {
            Self::Merged { ours_lines, .. } | Self::Conflict { ours_lines, .. } => ours_lines,
        }
    }

    #[must_use]
    pub fn theirs(&self) -> &[String] {
        match self {
            Self::Merged { theirs_lines, .. } | Self::Conflict { theirs_lines, .. } => theirs_lines,
        }
    }

    /// Where the two sides differ, with ours as the old lines and theirs as the new.
    ///
    /// # Errors
    ///
    /// Returns the git error when the sides will not diff.
    pub fn differing_runs(&self) -> Result<Vec<LineRun>, git2::Error> {
        changed_runs(Compared {
            old: self.ours(),
            new: self.theirs(),
        })
    }
}

#[derive(Clone, Copy)]
pub struct Sides<'a> {
    pub ours: &'a str,
    pub theirs: &'a str,
}

#[derive(Debug)]
pub enum ReadError {
    UnclosedConflict,
    Git(git2::Error),
}

impl From<git2::Error> for ReadError {
    fn from(error: git2::Error) -> Self {
        Self::Git(error)
    }
}

/// What git merged is read from the file, never merged again, so the result keeps the
/// user's diff algorithm, merge drivers and later edits.
///
/// # Errors
///
/// Returns `UnclosedConflict` when a conflict in the file never closes, and the git
/// error when a side will not diff against the file.
pub fn regions(
    sides: Sides<'_>,
    working: &str,
    marker_size: usize,
) -> Result<Vec<MergeRegion>, ReadError> {
    let pieces = match read(working, marker_size) {
        Reading::Conflicts(pieces) => pieces,
        Reading::Unclosed => return Err(ReadError::UnclosedConflict),
        Reading::NoConflict => vec![Piece::Merged(split_lines(working))],
    };

    Ok(regions_of(sides, &pieces)?)
}

/// # Errors
///
/// Returns the git error when a side will not diff against the file.
pub fn unmerged_regions(sides: Sides<'_>) -> Result<Vec<MergeRegion>, git2::Error> {
    regions_of(sides, &whole_file_conflict(sides))
}

fn regions_of(sides: Sides<'_>, pieces: &[Piece<'_>]) -> Result<Vec<MergeRegion>, git2::Error> {
    let ours = split_lines(sides.ours);
    let theirs = split_lines(sides.theirs);
    let ours_slices = side_slices(&ours, pieces, Side::Ours)?;
    let theirs_slices = side_slices(&theirs, pieces, Side::Theirs)?;

    let mut regions = pieces
        .iter()
        .zip(ours_slices.into_iter().zip(theirs_slices))
        .filter_map(|(piece, (ours_slice, theirs_slice))| match piece {
            Piece::Merged(merged)
                if merged.is_empty() && ours_slice.is_empty() && theirs_slice.is_empty() =>
            {
                None
            }
            Piece::Merged(merged) => Some(MergeRegion::Merged {
                ours_lines: owned(&ours[ours_slice]),
                theirs_lines: owned(&theirs[theirs_slice]),
                merged_lines: owned(merged),
            }),
            Piece::Conflict(conflict) => Some(MergeRegion::Conflict {
                ours_lines: owned(&conflict.ours),
                theirs_lines: owned(&conflict.theirs),
            }),
        })
        .collect();

    give_the_final_newline_to_its_sides(&mut regions, sides);

    Ok(regions)
}

/// Git ends its closing marker with a newline whatever the sides end with, so where a
/// conflict ends the file, the newline after it belongs to the sides that have one. Kept
/// as merged text, it would end the file in a newline that taking a side without one
/// does not give.
fn give_the_final_newline_to_its_sides(regions: &mut Vec<MergeRegion>, sides: Sides<'_>) {
    let [
        ..,
        MergeRegion::Conflict {
            ours_lines: ours_conflict,
            theirs_lines: theirs_conflict,
        },
        MergeRegion::Merged {
            ours_lines,
            theirs_lines,
            merged_lines,
        },
    ] = regions.as_mut_slice()
    else {
        return;
    };

    let is_newline = |lines: &[String]| lines == [""];
    let is_newline_or_nothing = |lines: &[String]| lines.is_empty() || is_newline(lines);
    if !is_newline(merged_lines)
        || !is_newline_or_nothing(ours_lines)
        || !is_newline_or_nothing(theirs_lines)
        || (is_newline(ours_lines) && is_newline(theirs_lines))
    {
        return;
    }

    if ours_lines.is_empty() {
        drop_added_carriage_return(ours_conflict, sides.ours);
    }
    if theirs_lines.is_empty() {
        drop_added_carriage_return(theirs_conflict, sides.theirs);
    }
    ours_conflict.append(ours_lines);
    theirs_conflict.append(theirs_lines);
    regions.pop();
}

/// Where the file's lines end in carriage returns, so does the newline git adds after a
/// side that ends without one.
fn drop_added_carriage_return(conflict: &mut [String], side: &str) {
    if let Some(last) = conflict.last_mut()
        && last.ends_with('\r')
        && !side.ends_with('\r')
    {
        last.pop();
    }
}

fn whole_file_conflict(sides: Sides<'_>) -> Vec<Piece<'_>> {
    let ours = split_lines(sides.ours);
    let theirs = split_lines(sides.theirs);
    let shared_start = ours
        .iter()
        .zip(&theirs)
        .take_while(|(our, their)| our == their)
        .count();
    let shared_end = ours[shared_start..]
        .iter()
        .rev()
        .zip(theirs[shared_start..].iter().rev())
        .take_while(|(our, their)| our == their)
        .count();

    vec![
        Piece::Merged(ours[..shared_start].to_vec()),
        Piece::Conflict(ConflictLines {
            base: None,
            ours: ours[shared_start..ours.len() - shared_end].to_vec(),
            theirs: theirs[shared_start..theirs.len() - shared_end].to_vec(),
        }),
        Piece::Merged(ours[ours.len() - shared_end..].to_vec()),
    ]
}

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|&line| line.to_owned()).collect()
}

#[cfg(test)]
mod tests;
