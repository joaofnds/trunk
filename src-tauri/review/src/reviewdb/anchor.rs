//! Mapping between an in-memory `Anchor` and the anchor columns `threads` and
//! `drafts` share.
//!
//! Three shapes persist as one column set: a diff-anchored thread carries the
//! full `Anchor`, a commit-level note carries only a `commit_oid`, and a
//! current-file thread carries neither, naming its file through the content pin
//! columns `threads` alone holds. `anchor_kind` is what tells them apart.

use crate::types::{Anchor, ContentPin, Side, Source};
use rusqlite::Row;

pub const DIFF: &str = "diff";
pub const COMMIT: &str = "commit";
pub const NONE: &str = "none";
pub const CURRENT_FILE: &str = "current_file";

/// The anchor columns, ready to bind.
pub struct Columns {
    pub kind: &'static str,
    pub commit_oid: Option<String>,
    pub file_path: Option<String>,
    pub source: Option<Source>,
    pub side: Option<Side>,
    pub start_line: Option<u32>,
    pub end_line: Option<u32>,
}

impl Columns {
    const fn empty(kind: &'static str) -> Self {
        Self {
            kind,
            commit_oid: None,
            file_path: None,
            source: None,
            side: None,
            start_line: None,
            end_line: None,
        }
    }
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
        Target::Diff(anchor) => Columns {
            kind: DIFF,
            commit_oid: Some(anchor.commit_oid.clone()),
            file_path: Some(anchor.file_path.clone()),
            source: Some(anchor.source.clone()),
            side: Some(anchor.side.clone()),
            start_line: Some(anchor.start_line),
            end_line: Some(anchor.end_line),
        },
        Target::Commit(oid) => Columns {
            commit_oid: Some(oid.to_string()),
            ..Columns::empty(COMMIT)
        },
        // The pin's own range goes in the shared line columns so the doc and the
        // CLI render a current-file thread through the same path as any other.
        // `source` and `side` stay null: a working-tree file has one side.
        Target::CurrentFile(pin) => Columns {
            file_path: Some(pin.file_path.clone()),
            start_line: Some(pin.start_line),
            end_line: Some(pin.end_line),
            ..Columns::empty(CURRENT_FILE)
        },
        Target::None => Columns::empty(NONE),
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

/// What a row's anchor columns name: the lines of a diff, a whole commit, or neither.
#[derive(Debug)]
pub struct Place {
    pub anchor: Option<Anchor>,
    pub commit_oid: Option<String>,
}

/// Read the anchor columns back.
///
/// # Errors
///
/// Returns the `SQLite` error when a column will not read, as when a diff anchor names no
/// commit or a line number is one no file has. Failing beats defaulting, since a wrong
/// line would render a real comment against code it was not written on.
pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Place> {
    let kind: String = row.get("anchor_kind")?;
    if kind != DIFF {
        return Ok(Place {
            anchor: None,
            commit_oid: row.get("commit_oid")?,
        });
    }

    Ok(Place {
        anchor: Some(Anchor {
            commit_oid: row.get("commit_oid")?,
            file_path: row.get("file_path")?,
            source: row.get("source")?,
            side: row.get("side")?,
            start_line: row.get("start_line")?,
            end_line: row.get("end_line")?,
        }),
        commit_oid: None,
    })
}

/// The names of the anchor columns, in the order `Columns` declares them.
pub const COLUMNS: &str = "anchor_kind, commit_oid, file_path, source, side, start_line, end_line";

#[cfg(test)]
mod tests;
