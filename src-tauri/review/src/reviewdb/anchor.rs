//! Mapping between a `Target` and the columns `threads` and `drafts` store it in.
//!
//! Every target persists as one column set, and `anchor_kind` tells them apart. Only
//! `threads` has the content pin columns, so a draft never names a current file.

use super::drafts::Draft;
use super::stored_commit::StoredCommit;
use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::content_pin::ContentPin;
use crate::target::{Scope, Target};
use rusqlite::Row;
use trunk_git::commit_id::CommitId;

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
    pub(super) commit_oid: Option<String>,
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
                commit_oid: Some(oid.to_string()),
                ..Self::empty(Kind::Commit)
            },
            Target::CurrentFile { pin, .. } => Self::of_pin(pin),
            Target::None => Self::empty(Kind::None),
        }
    }

    /// No commit is written as an empty id, because an older Trunk open on the same store
    /// refuses to read a null one.
    pub(super) fn of_draft(draft: &'a Draft) -> Self {
        let commit_oid = draft.commit_oid.map(|oid| oid.to_string());

        Self {
            commit_oid: Some(commit_oid.unwrap_or_default()),
            ..Self::of_lines(&draft.lines)
        }
    }

    fn of_anchor(anchor: &'a Anchor) -> Self {
        Self {
            commit_oid: Some(anchor.commit_oid.to_string()),
            ..Self::of_lines(&anchor.lines)
        }
    }

    fn of_lines(lines: &'a FileLines) -> Self {
        Self {
            file_path: Some(&lines.file_path),
            source: Some(&lines.source),
            side: Some(&lines.side),
            start_line: Some(lines.start_line),
            end_line: Some(lines.end_line),
            ..Self::empty(Kind::Diff)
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
pub(super) fn from_row(row: &Row<'_>) -> rusqlite::Result<Target> {
    Ok(match row.get("anchor_kind")? {
        Kind::Diff => Target::Diff {
            anchor: read_anchor(row)?,
            scope: read_scope(row)?,
        },
        Kind::Commit => Target::Commit(read_commit(row)?),
        Kind::CurrentFile => Target::CurrentFile {
            pin: read_pin(row)?,
            scope: read_scope(row)?,
        },
        Kind::None => Target::None,
    })
}

fn read_anchor(row: &Row<'_>) -> rusqlite::Result<Anchor> {
    Ok(Anchor {
        commit_oid: read_commit(row)?,
        lines: read_lines(row)?,
    })
}

fn read_commit(row: &Row<'_>) -> rusqlite::Result<CommitId> {
    row.get("commit_oid").map(StoredCommit::id)
}

pub(super) fn read_lines(row: &Row<'_>) -> rusqlite::Result<FileLines> {
    Ok(FileLines {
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
