mod patch;

use std::ffi::OsString;
use std::path::Path;

use serde::Serialize;
use trunk_git::error::TrunkError;
use trunk_git::git_path::GitPath;
use trunk_git::history_start::HistoryStart;
use trunk_git::line_span::LineSpan;
use ts_rs::TS;

use crate::history::file_history::page::Page;
use crate::history::file_history::{
    CameFrom, Change, CommitFields, FORMAT, FileChange, read_fields, run_log,
};
use crate::history::git::HistoryGit;
use patch::Patch;

pub(crate) struct LineHistoryQuery {
    pub start: HistoryStart,
    /// One block, since git up to 2.51.0 drops or misattributes commits where several
    /// `-L` ranges' histories meet.
    pub lines: LineSpan,
    pub page: Page,
}

pub(crate) async fn line_history(
    dir: &Path,
    query: &LineHistoryQuery,
) -> Result<LineHistory, TrunkError> {
    let path = query.start.path.as_path()?;
    let history_git = HistoryGit::reading(dir, &query.start).await?;
    let mut git = history_git.command();
    // The user's config can print a signature into the log, drop the a/ and b/ from
    // paths, or strip the space that opens a blank line, and each breaks the records
    // Trunk reads. It can also turn off the rename detection the history follows.
    git.args(["-c", "log.showSignature=false"])
        .args(["-c", "diff.suppressBlankEmpty=false"])
        .args(["log", "--no-color", "--encoding=UTF-8", "--no-textconv"])
        .args(["--src-prefix=a/", "--dst-prefix=b/", "-M"])
        .arg(format!("--format={FORMAT}%x00"))
        .arg(format!("--max-count={}", query.page.read_to()));
    let lines = query.lines;
    let mut range = OsString::from(format!("-L{},{}:", lines.first(), lines.last()));
    range.push(path);
    git.arg(range);
    git.arg(query.start.commit.to_string());

    let output = run_log(git, &history_git).await?;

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
    /// None for a merge that changed the lines while joining its parents, and for a
    /// binary version, since git prints no lines for either.
    pub lines: Option<FollowedLines>,
}

/// The first line the commit wrote, or the first it left where it only removed some.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct FollowedLines {
    /// Numbered from 1, as the commit left the file.
    pub number: u32,
    pub text: String,
    pub written: u32,
}

struct LineLog<'a> {
    path: &'a GitPath,
    records: &'a [u8],
}

impl LineLog<'_> {
    /// Git prints no patch for some commits, and such a one keeps the path the commit
    /// read before it held the lines under.
    fn changes(&self) -> Result<Vec<LineChange>, TrunkError> {
        let mut changes = Vec::new();
        let mut carried = self.path.clone();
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
    earlier_path: Option<GitPath>,
}

fn line_change(
    fields: CommitFields<'_>,
    carried: &GitPath,
    patch: Option<Patch>,
) -> Result<ReadChange, TrunkError> {
    let Some(patch) = patch else {
        let file = FileChange::new(fields, carried.as_bytes(), Change::Edited)?;
        return Ok(ReadChange {
            change: LineChange { file, lines: None },
            earlier_path: None,
        });
    };

    let change = match &patch.old_path {
        None => Change::Added,
        Some(old) if *old == patch.new_path => Change::Edited,
        Some(old) => Change::Renamed(CameFrom {
            edited: true,
            ..CameFrom::path(old.as_bytes())
        }),
    };
    let file = FileChange::new(fields, patch.new_path.as_bytes(), change)?;

    Ok(ReadChange {
        change: LineChange {
            file,
            lines: patch.lines,
        },
        earlier_path: patch.old_path,
    })
}

#[cfg(test)]
mod engine_tests;

#[cfg(test)]
mod tests;
