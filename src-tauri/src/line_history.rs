//! The commits that changed a range of a file's lines, through the file's renames.
//!
//! The user's git reads them with `git log -L`, as it would in their terminal
//! (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

mod patch;

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::path::Path;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::error::TrunkError;

use crate::boundary::Boundary;
use crate::file_history::{Change, CommitFields, FORMAT, FileChange, read_fields, run_log};
use patch::Patch;

/// The changes to a block of one file's lines from a commit back, newest first, a
/// page at a time.
pub struct LineHistoryQuery<'a> {
    pub commit: git2::Oid,
    pub path: &'a [u8],
    /// The lines followed, numbered from 1, the last part of them. One block, since
    /// git up to 2.51.0 drops or misattributes commits where several `-L` ranges'
    /// histories meet.
    pub lines: RangeInclusive<u32>,
    /// How many of the newest changes an earlier page already showed.
    pub skip: u32,
    pub limit: u32,
}

/// Reads the history `query` asks for in the repository at `dir` with the user's git.
///
/// # Errors
///
/// Returns `file_history_error` with git's reason when git will not start or refuses,
/// as it does for a range past the file's end, `file_history_timeout` when git runs
/// past its deadline, and `file_history_output` when its output breaks the format
/// Trunk asked for. In a partial clone, returns what [`Boundary::refusal_of`] names.
pub async fn line_history(
    dir: &Path,
    query: &LineHistoryQuery<'_>,
) -> Result<LineHistory, TrunkError> {
    let path = trunk_git::staging::git_path(query.path)?;
    let boundary = Boundary::reading(dir, query.commit, query.path)?;
    let mut git = boundary.git();
    // A signature printed into the log, or paths without the a/ and b/ the user's
    // config can drop, would break the records Trunk reads.
    git.args(["-c", "log.showSignature=false"])
        .args(["log", "--no-color", "--encoding=UTF-8", "--no-textconv"])
        .args(["--src-prefix=a/", "--dst-prefix=b/"])
        .arg(format!("--format={FORMAT}%x00"))
        .arg(format!(
            "--max-count={}",
            u64::from(query.skip) + u64::from(query.limit) + 1
        ));
    let lines = &query.lines;
    let mut range = OsString::from(format!("-L{},{}:", lines.start(), lines.end()));
    range.push(path);
    git.arg(range);
    git.arg(query.commit.to_string());

    let output = run_log(git, &boundary).await?;

    let skip = usize::try_from(query.skip).unwrap_or(usize::MAX);
    let limit = usize::try_from(query.limit).unwrap_or(usize::MAX);
    let mut changes: Vec<LineChange> = parse_line_log(&output, query.path)?
        .into_iter()
        .skip(skip)
        .collect();

    let more = changes.len() > limit;
    changes.truncate(limit);
    Ok(LineHistory { changes, more })
}

/// One page of a range's history.
#[derive(Debug, Default, Serialize, PartialEq, Eq, TS)]
pub struct LineHistory {
    pub changes: Vec<LineChange>,
    /// Older changes stand behind the last one, for a later page to read.
    pub more: bool,
}

/// One commit's change to the lines.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub struct LineChange {
    #[serde(flatten)]
    pub file: FileChange,
    /// The followed lines as the commit left them, a run for each range git followed,
    /// in the file's order. None for a merge that changed them while joining its
    /// parents, for which git prints no patch.
    pub ranges: Vec<LineRange>,
}

/// A run of the followed lines in the file a commit left.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub struct LineRange {
    /// The number of the run's first line, from 1.
    pub start: u32,
    pub lines: Vec<RangeLine>,
}

/// One followed line as a commit left it.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub struct RangeLine {
    pub text: String,
    /// The commit wrote this line, where it left the others as they were.
    pub changed: bool,
}

/// Reads the records `git log -L` prints for [`FORMAT`] when the history starts at
/// `path`.
///
/// After its fields, each commit holds the patch git prints for the lines, or no
/// patch where a merge changed them while joining its parents. Such a merge keeps the
/// path the commit read before it held the lines under.
///
/// # Errors
///
/// Returns `file_history_output` when the output breaks that format.
pub fn parse_line_log(output: &[u8], path: &[u8]) -> Result<Vec<LineChange>, TrunkError> {
    let mut changes = Vec::new();
    let mut carried = path.to_vec();
    let mut rest = output;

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

/// A commit's change to the lines, and the path the lines had before it where the
/// patch names one.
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
        Some(old) => {
            let (old_path, old_path_bytes) = trunk_git::repository::display_git_path(old);
            Change::Renamed {
                old_path,
                old_path_bytes,
                edited: true,
            }
        }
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
