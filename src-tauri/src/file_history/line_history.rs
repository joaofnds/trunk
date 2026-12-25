mod patch;

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::path::Path;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::error::TrunkError;
use trunk_git::history_start::HistoryStart;

use crate::boundary::Boundary;
use crate::file_history::page::Page;
use crate::file_history::{
    CameFrom, Change, CommitFields, FORMAT, FileChange, read_fields, run_log,
};
use patch::Patch;

pub(crate) struct LineHistoryQuery {
    pub start: HistoryStart,
    /// The lines followed, numbered from 1, the last part of them. One block, since
    /// git up to 2.51.0 drops or misattributes commits where several `-L` ranges'
    /// histories meet.
    pub lines: RangeInclusive<u32>,
    pub page: Page,
}

pub(crate) async fn line_history(
    dir: &Path,
    query: &LineHistoryQuery,
) -> Result<LineHistory, TrunkError> {
    let path = trunk_git::git_path::git_path(&query.start.path)?;
    let boundary = Boundary::reading(dir, &query.start)?;
    let mut git = boundary.git();
    // The user's config can print a signature into the log, drop the a/ and b/ from
    // paths, or strip the space that opens a blank line, and each breaks the records
    // Trunk reads. It can also turn off the rename detection the history follows.
    git.args(["-c", "log.showSignature=false"])
        .args(["-c", "diff.suppressBlankEmpty=false"])
        .args(["log", "--no-color", "--encoding=UTF-8", "--no-textconv"])
        .args(["--src-prefix=a/", "--dst-prefix=b/", "-M"])
        .arg(format!("--format={FORMAT}%x00"))
        .arg(format!("--max-count={}", query.page.read_to()));
    let lines = &query.lines;
    let mut range = OsString::from(format!("-L{},{}:", lines.start(), lines.end()));
    range.push(path);
    git.arg(range);
    git.arg(query.start.commit.to_string());

    let output = run_log(git, &boundary).await?;

    let log = LineLog {
        path: &query.start.path,
        records: &output,
    };
    let (changes, more) = query.page.of(log.changes()?);
    Ok(LineHistory { changes, more })
}

#[derive(Debug, Default, Serialize, PartialEq, Eq, TS)]
pub(crate) struct LineHistory {
    pub changes: Vec<LineChange>,
    pub more: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct LineChange {
    #[serde(flatten)]
    pub file: FileChange,
    /// The followed lines as the commit left them, a run for each range git followed,
    /// in the file's order. None for a merge that changed them while joining its
    /// parents, for which git prints no patch.
    pub ranges: Vec<LineRange>,
}

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct LineRange {
    /// The number of the run's first line, from 1.
    pub start: u32,
    pub lines: Vec<RangeLine>,
}

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct RangeLine {
    pub text: String,
    pub changed: bool,
}

struct LineLog<'a> {
    path: &'a [u8],
    records: &'a [u8],
}

impl LineLog<'_> {
    /// After its fields, each commit holds the patch git prints for the lines, or no
    /// patch where a merge changed them while joining its parents. Such a merge keeps the
    /// path the commit read before it held the lines under.
    fn changes(&self) -> Result<Vec<LineChange>, TrunkError> {
        let mut changes = Vec::new();
        let mut carried = self.path.to_vec();
        let mut rest = self.records;

        while !rest.is_empty() {
            let fields;
            (fields, rest) = read_fields(rest)?;
            let end = rest
                .windows(2)
                .position(|pair| pair == b"\n\x1e")
                .map_or(rest.len(), |at| at + 1);
            let body;
            (body, rest) = rest.split_at(end);

            let change = line_change(fields, &carried, Patch::parse(body)?)?;
            if let Some(earlier) = change.earlier_path {
                carried = earlier;
            }
            changes.push(change.change);
        }

        Ok(changes)
    }
}

struct ReadChange {
    change: LineChange,
    earlier_path: Option<Vec<u8>>,
}

fn line_change(
    fields: CommitFields<'_>,
    carried: &[u8],
    patch: Option<Patch>,
) -> Result<ReadChange, TrunkError> {
    let Some(patch) = patch else {
        let file = FileChange::new(fields, carried, Change::Edited)?;
        return Ok(ReadChange {
            change: LineChange {
                file,
                ranges: Vec::new(),
            },
            earlier_path: None,
        });
    };

    let change = match &patch.old_path {
        None => Change::Added,
        Some(old) if *old == patch.new_path => Change::Edited,
        Some(old) => Change::Renamed(CameFrom::path(old, true)),
    };
    let file = FileChange::new(fields, &patch.new_path, change)?;

    Ok(ReadChange {
        change: LineChange {
            file,
            ranges: patch.ranges,
        },
        earlier_path: patch.old_path,
    })
}

#[cfg(test)]
mod engine_tests;

#[cfg(test)]
mod tests;
