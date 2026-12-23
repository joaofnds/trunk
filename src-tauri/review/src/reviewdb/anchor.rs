//! Mapping between a `Target` and the columns `threads` and `drafts` store it in.
//!
//! Every target persists as one column set, and `anchor_kind` tells them apart. Only
//! `threads` has the content pin columns, so a draft never names a current file.

use crate::anchor::{Anchor, Side, Source};
use crate::content_pin::ContentPin;
use crate::target::{Scope, Target};
use rusqlite::Row;

/// Which target a row's columns hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Diff,
    Commit,
    CurrentFile,
    None,
}

/// The anchor columns, ready to bind.
pub(super) struct Columns<'a> {
    pub(super) kind: Kind,
    pub(super) commit_oid: Option<&'a str>,
    pub(super) file_path: Option<&'a str>,
    pub(super) source: Option<&'a Source>,
    pub(super) side: Option<&'a Side>,
    pub(super) start_line: Option<u32>,
    pub(super) end_line: Option<u32>,
}

/// The names of the anchor columns, in the order `Columns` declares them.
pub(super) const COLUMNS: &str =
    "anchor_kind, commit_oid, file_path, source, side, start_line, end_line";

impl<'a> Columns<'a> {
    pub(super) fn of(target: &'a Target) -> Self {
        match target {
            Target::Diff { anchor, .. } => Self::of_anchor(anchor),
            Target::Commit(oid) => Self {
                commit_oid: Some(oid),
                ..Self::empty(Kind::Commit)
            },
            Target::CurrentFile { pin, .. } => Self::of_pin(pin),
            Target::None => Self::empty(Kind::None),
        }
    }

    pub(super) fn of_draft(anchor: Option<&'a Anchor>) -> Self {
        anchor.map_or_else(|| Self::empty(Kind::None), Self::of_anchor)
    }

    fn of_anchor(anchor: &'a Anchor) -> Self {
        Self {
            kind: Kind::Diff,
            commit_oid: Some(&anchor.commit_oid),
            file_path: Some(&anchor.file_path),
            source: Some(&anchor.source),
            side: Some(&anchor.side),
            start_line: Some(anchor.start_line),
            end_line: Some(anchor.end_line),
        }
    }

    fn of_pin(pin: &'a ContentPin) -> Self {
        Self {
            file_path: Some(&pin.file_path),
            start_line: Some(pin.start_line),
            end_line: Some(pin.end_line),
            ..Self::empty(Kind::CurrentFile)
        }
    }

    const fn empty(kind: Kind) -> Self {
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

/// Read a row's target back.
///
/// # Errors
///
/// Returns the `SQLite` error when a column its kind needs will not read, as when a diff
/// anchor names no commit or a line number is one no file has. Failing beats defaulting,
/// since a wrong line would render a real comment against code it was not written on.
pub(super) fn from_row(row: &Row<'_>) -> rusqlite::Result<Target> {
    Ok(match row.get("anchor_kind")? {
        Kind::Diff => Target::Diff {
            anchor: read_anchor(row)?,
            scope: read_scope(row)?,
        },
        Kind::Commit => Target::Commit(row.get("commit_oid")?),
        Kind::CurrentFile => Target::CurrentFile {
            pin: read_pin(row)?,
            scope: read_scope(row)?,
        },
        Kind::None => Target::None,
    })
}

fn read_anchor(row: &Row<'_>) -> rusqlite::Result<Anchor> {
    Ok(Anchor {
        commit_oid: row.get("commit_oid")?,
        file_path: row.get("file_path")?,
        source: row.get("source")?,
        side: row.get("side")?,
        start_line: row.get("start_line")?,
        end_line: row.get("end_line")?,
    })
}

fn read_pin(row: &Row<'_>) -> rusqlite::Result<ContentPin> {
    Ok(ContentPin {
        file_path: row.get("file_path")?,
        block: row.get("pin_block")?,
        ordinal: row.get("pin_ordinal")?,
        start_line: row.get("start_line")?,
        end_line: row.get("end_line")?,
    })
}

fn read_scope(row: &Row<'_>) -> rusqlite::Result<Scope> {
    row.get("whole_file").map(Scope::of_flag)
}

#[cfg(test)]
mod tests;
