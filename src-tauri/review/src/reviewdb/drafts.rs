//! The per-repo draft row.
//!
//! A draft has no review foreign key, and that is the whole point: the composer
//! autosaves from the first keystroke while the review is still created at
//! submit, so a cancelled composer strands nothing. An earlier regression is
//! why this cannot be solved by moving auto-creation back to composer open.

use super::anchor::{self, Columns};
use super::statements::Statements;
use super::stored_commit::StoredCommit;
use super::{Store, repo_key};
use crate::anchor::FileLines;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::Path;
use trunk_git::commit_id::CommitId;
use trunk_git::error::TrunkError;
use ts_rs::TS;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct Draft {
    pub text: String,
    pub commit_oid: Option<CommitId>,
    pub lines: FileLines,
    pub whole_file: bool,
}

/// Store the repo's single draft, replacing whatever was there.
///
/// The composer saves on every keystroke, so this leaves the store's change counter alone:
/// moving it would have every watcher read all the threads again while the user types.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub fn autosave(
    store: &Store,
    repo_path: &Path,
    draft: &Draft,
    now: i64,
) -> Result<(), TrunkError> {
    store.write_quiet(|tx| save(tx, repo_path, draft, now))
}

fn save(conn: &Connection, repo_path: &Path, draft: &Draft, now: i64) -> Result<(), TrunkError> {
    let cols = columns_of(draft);

    conn.run(
        &format!(
            "INSERT INTO drafts (repo_path, body, {}, updated_at, whole_file)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(repo_path) DO UPDATE SET
                 body = excluded.body,
                 anchor_kind = excluded.anchor_kind,
                 commit_oid = excluded.commit_oid,
                 file_path = excluded.file_path,
                 source = excluded.source,
                 side = excluded.side,
                 start_line = excluded.start_line,
                 end_line = excluded.end_line,
                 updated_at = excluded.updated_at,
                 whole_file = excluded.whole_file",
            anchor::COLUMNS
        ),
        rusqlite::params![
            repo_key(repo_path),
            draft.text,
            cols.kind,
            cols.commit_oid,
            cols.file_path,
            cols.source,
            cols.side,
            cols.start_line,
            cols.end_line,
            now,
            draft.whole_file,
        ],
    )?;

    Ok(())
}

/// No commit is written as an empty id, because an older Trunk open on the same store
/// refuses to read a null one.
fn columns_of(draft: &Draft) -> Columns<'_> {
    let commit_oid = draft.commit_oid.map(|oid| oid.to_string());

    Columns {
        commit_oid: Some(commit_oid.unwrap_or_default()),
        ..Columns::of_lines(&draft.lines)
    }
}

/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn get(conn: &Connection, repo_path: &Path) -> Result<Option<Draft>, TrunkError> {
    conn.first(
        "SELECT body, whole_file, NULLIF(commit_oid, '') AS commit_oid,
             file_path, source, side, start_line, end_line
         FROM drafts WHERE repo_path = ?1 AND anchor_kind = 'diff'",
        [repo_key(repo_path)],
        |row| {
            Ok(Draft {
                text: row.get("body")?,
                commit_oid: row
                    .get::<_, Option<StoredCommit>>("commit_oid")?
                    .map(StoredCommit::id),
                lines: anchor::read_lines(row)?,
                whole_file: row.get("whole_file")?,
            })
        },
    )
}

/// Drop the repo's draft, which no one sees but the composer that wrote it, so this leaves
/// the store's change counter alone as [`autosave`] does.
///
/// # Errors
///
/// Returns the `SQLite` error when the write fails.
pub fn discard(store: &Store, repo_path: &Path) -> Result<(), TrunkError> {
    store.write_quiet(|tx| delete(tx, repo_path))
}

pub(crate) fn delete(conn: &Connection, repo_path: &Path) -> Result<(), TrunkError> {
    conn.run(
        "DELETE FROM drafts WHERE repo_path = ?1",
        [repo_key(repo_path)],
    )?;

    Ok(())
}
