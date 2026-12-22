//! Mapping between an in-memory `Anchor` and the anchor columns `threads` and
//! `drafts` share.
//!
//! Three shapes persist as one column set: a diff-anchored thread carries the
//! full `Anchor`, a commit-level note carries only a `commit_oid`, and a
//! current-file thread carries neither, naming its file through the content pin
//! columns `threads` alone holds. `anchor_kind` is what tells them apart.

use crate::types::{Anchor, ContentPin, Side, Source};
use rusqlite::Row;
use trunk_git::error::{Code, TrunkError};

pub const DIFF: &str = "diff";
pub const COMMIT: &str = "commit";
pub const NONE: &str = "none";
pub const CURRENT_FILE: &str = "current_file";

/// The anchor columns, ready to bind.
pub struct Columns {
    pub kind: &'static str,
    pub commit_oid: Option<String>,
    pub file_path: Option<String>,
    pub source: Option<&'static str>,
    pub side: Option<&'static str>,
    pub start_line: Option<i64>,
    pub end_line: Option<i64>,
}

/// What a thread is anchored to. A row carries exactly one of these, and
/// `anchor_kind` is what says which.
#[derive(Debug, Clone)]
pub enum Target<'a> {
    Diff(&'a Anchor),
    Commit(&'a str),
    CurrentFile(&'a ContentPin),
    None,
}

#[must_use]
pub fn to_columns(target: &Target) -> Columns {
    match *target {
        Target::Diff(a) => Columns {
            kind: DIFF,
            commit_oid: Some(a.commit_oid.clone()),
            file_path: Some(a.file_path.clone()),
            source: Some(source_str(&a.source)),
            side: Some(side_str(&a.side)),
            start_line: Some(i64::from(a.start_line)),
            end_line: Some(i64::from(a.end_line)),
        },
        Target::Commit(oid) => Columns {
            kind: COMMIT,
            commit_oid: Some(oid.to_string()),
            file_path: None,
            source: None,
            side: None,
            start_line: None,
            end_line: None,
        },
        // The pin's own range goes in the shared line columns so the doc and the
        // CLI render a current-file thread through the same path as any other.
        // `source` and `side` stay null: a working-tree file has one side.
        Target::CurrentFile(pin) => Columns {
            kind: CURRENT_FILE,
            commit_oid: None,
            file_path: Some(pin.file_path.clone()),
            source: None,
            side: None,
            start_line: Some(i64::from(pin.start_line)),
            end_line: Some(i64::from(pin.end_line)),
        },
        Target::None => Columns {
            kind: NONE,
            commit_oid: None,
            file_path: None,
            source: None,
            side: None,
            start_line: None,
            end_line: None,
        },
    }
}

/// The target a caller's optional anchor and commit oid describe, for the two
/// paths that never carry a content pin.
#[must_use]
pub const fn target_of<'a>(anchor: Option<&'a Anchor>, commit_oid: Option<&'a str>) -> Target<'a> {
    match (anchor, commit_oid) {
        (Some(a), _) => Target::Diff(a),
        (None, Some(oid)) => Target::Commit(oid),
        (None, None) => Target::None,
    }
}

/// Read the anchor columns back, given the index of `anchor_kind` and the six
/// columns following it in the same order `to_columns` writes them.
///
/// # Errors
///
/// Returns `store` when the row's anchor columns do not describe an anchor
/// this build knows, and the `SQLite` error when a column will not read.
pub fn from_row(row: &Row, first: usize) -> Result<(Option<Anchor>, Option<String>), TrunkError> {
    let kind: String = row.get(first).map_err(super::sqlite_error)?;
    let commit_oid: Option<String> = row.get(first + 1).map_err(super::sqlite_error)?;

    if kind != DIFF {
        return Ok((None, commit_oid));
    }

    let anchor = Anchor {
        commit_oid: commit_oid.ok_or_else(|| bad_row("a diff anchor with no commit_oid"))?,
        file_path: row.get(first + 2).map_err(super::sqlite_error)?,
        source: source_from(
            &row.get::<_, String>(first + 3)
                .map_err(super::sqlite_error)?,
        )?,
        side: side_from(
            &row.get::<_, String>(first + 4)
                .map_err(super::sqlite_error)?,
        )?,
        start_line: line_number(row, first + 5)?,
        end_line: line_number(row, first + 6)?,
    };

    Ok((Some(anchor), None))
}

/// The anchor column names, in the order `to_columns` and `from_row` agree on.
pub const COLUMNS: &str = "anchor_kind, commit_oid, file_path, source, side, start_line, end_line";

const fn source_str(source: &Source) -> &'static str {
    match source {
        Source::Diff => "Diff",
        Source::FullFile => "FullFile",
    }
}

fn source_from(raw: &str) -> Result<Source, TrunkError> {
    match raw {
        "Diff" => Ok(Source::Diff),
        "FullFile" => Ok(Source::FullFile),
        other => Err(bad_row(&format!("unknown anchor source {other:?}"))),
    }
}

const fn side_str(side: &Side) -> &'static str {
    match side {
        Side::Old => "Old",
        Side::New => "New",
    }
}

fn side_from(raw: &str) -> Result<Side, TrunkError> {
    match raw {
        "Old" => Ok(Side::Old),
        "New" => Ok(Side::New),
        other => Err(bad_row(&format!("unknown anchor side {other:?}"))),
    }
}

/// A stored line number, refusing a value no line number can hold rather than
/// wrapping it into one.
fn line_number(row: &Row, column: usize) -> Result<u32, TrunkError> {
    let stored: i64 = row.get(column).map_err(super::sqlite_error)?;

    u32::try_from(stored).map_err(|_| bad_row(&format!("line number out of range: {stored}")))
}

/// A stored row this module could not have written. Failing beats defaulting:
/// an unrecognised `side` silently read as `New` renders a real comment against
/// the wrong side of the diff, with nothing anomalous on screen.
fn bad_row(what: &str) -> TrunkError {
    TrunkError::new(Code::Store, format!("corrupt anchor row: {what}"))
}

#[cfg(test)]
mod tests;
