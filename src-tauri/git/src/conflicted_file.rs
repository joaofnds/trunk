//! A conflicted file as git left it in the working tree, read into the regions the
//! merge editor shows: what git merged, and each conflict with both sides' lines.

mod ancestor;
mod markers;
mod pieces;
mod side_slices;

pub use ancestor::{ShownConflict, marked_ancestor};
pub use pieces::{DEFAULT_MARKER_SIZE, holds_conflict};

use serde::Serialize;
use ts_rs::TS;

use pieces::{ConflictLines, Piece, Reading, Side, read, split_lines};
use side_slices::side_slices;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum MergeRegion {
    /// Lines git merged without a conflict, beside what each side holds there.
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
    /// What the current side holds here.
    #[must_use]
    pub fn ours(&self) -> &[String] {
        match self {
            Self::Merged { ours_lines, .. } | Self::Conflict { ours_lines, .. } => ours_lines,
        }
    }

    /// What the incoming side holds here.
    #[must_use]
    pub fn theirs(&self) -> &[String] {
        match self {
            Self::Merged { theirs_lines, .. } | Self::Conflict { theirs_lines, .. } => theirs_lines,
        }
    }
}

/// The two versions a conflict is between, with the line endings the file has on disk.
#[derive(Clone, Copy)]
pub struct Sides<'a> {
    pub ours: &'a str,
    pub theirs: &'a str,
}

#[derive(Debug)]
pub enum ReadError {
    /// A conflict opens and never closes, so the file cannot be read as git wrote it.
    UnclosedConflict,
    Git(git2::Error),
}

impl From<git2::Error> for ReadError {
    fn from(error: git2::Error) -> Self {
        Self::Git(error)
    }
}

/// The regions of `working`, the file git wrote with conflict markers of `marker_size`
/// characters, beside the two sides it merged.
///
/// What git merged is read from the file, never merged again, so the result is the one
/// the user's git produced, its diff algorithm and merge drivers included, and any edit
/// the user made to the file since.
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

/// The regions of a file git did not merge, which it leaves as the current side: one
/// conflict between the sides, with the lines they share at each end merged.
///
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

/// The lines the sides share at each end stay merged, and the rest is the conflict.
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
