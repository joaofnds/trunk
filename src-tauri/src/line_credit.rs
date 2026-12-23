//! Who wrote each line a view shows.
//!
//! Above the newest commit the line origin names the uncommitted change that wrote
//! a line, or the history start that holds it. Below, the user's git blames the
//! start (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use ts_rs::TS;

use git2::Oid;
use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::line_origin::{LineOrigin, Refusal, UncommittedChange};
use trunk_git::press::ranges;

use crate::blame::{
    BlameCommit, BlameQuery, BlameRun, Credit, Detection, FileAtCommit, IgnoreLists,
    RememberedBlames,
};
use crate::shown_lines::ShownLines;

/// Lines a view asks who wrote.
#[derive(Debug, Clone)]
pub struct CreditQuery {
    pub shown: ShownLines,
    pub ignore_lists: IgnoreLists,
    pub detection: Detection,
}

/// Who wrote each asked line, or why no line of the file can be credited.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LineCredits {
    Credited {
        runs: Vec<CreditRun>,
        /// Each commit a run credits.
        commits: BTreeMap<CommitId, BlameCommit>,
    },
    Refused {
        reason: Refusal,
    },
}

/// Consecutive shown lines one source wrote.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub struct CreditRun {
    /// The run's first line in the shown file, numbered from 1.
    pub line: u32,
    pub count: u32,
    #[serde(flatten)]
    pub source: RunSource,
}

/// What wrote a run: a commit, where the lines stood together, or an uncommitted
/// change.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RunSource {
    Committed(CommittedLines),
    Uncommitted { change: UncommittedChange },
}

impl RunSource {
    /// What wrote a line `lines` below the first line of a run this wrote.
    fn below(&self, lines: u32) -> Self {
        match self {
            Self::Committed(committed) => Self::Committed(CommittedLines {
                source_line: committed.source_line + lines,
                ..committed.clone()
            }),
            Self::Uncommitted { .. } => self.clone(),
        }
    }
}

/// Lines a commit wrote, from where the first one stood in that commit.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
pub struct CommittedLines {
    pub commit: CommitId,
    pub source_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source_path_bytes: Option<Vec<u8>>,
    pub source_line: u32,
    pub credit: Credit,
    /// The file as it stood in the parent the commit changed it from.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<FileAtCommit>,
}

impl From<&BlameRun> for CommittedLines {
    fn from(run: &BlameRun) -> Self {
        Self {
            commit: run.commit,
            source_path: run.source_path.clone(),
            source_path_bytes: run.source_path_bytes.clone(),
            source_line: run.source_line,
            credit: run.credit,
            before: run.before.clone(),
        }
    }
}

/// Credits `origins`, the origins of `query`'s lines, asking `remembered` once for
/// each history start that holds some of them.
///
/// # Errors
///
/// Returns what [`RememberedBlames::blame`] returns, and `blame_output` when git
/// blames no line the start holds.
pub async fn credit(
    remembered: &RememberedBlames,
    dir: &Path,
    query: &CreditQuery,
    origins: Vec<LineOrigin>,
) -> Result<LineCredits, TrunkError> {
    let mut commits = BTreeMap::new();
    let mut answers = BTreeMap::new();
    for (start, lines) in held_lines(&origins) {
        let (commit, path) = &start;
        let blamed = remembered
            .blame(
                dir,
                &BlameQuery {
                    commit: *commit,
                    path: path.as_bytes(),
                    lines: ranges(&lines),
                    ignore_lists: query.ignore_lists,
                    detection: query.detection,
                },
            )
            .await?;
        commits.extend(blamed.commits);
        answers.insert(start, blamed.runs);
    }

    let mut runs: Vec<CreditRun> = Vec::new();
    for (line, origin) in (*query.shown.lines.start()..).zip(origins) {
        push(&mut runs, line, source_of(origin, &answers)?);
    }

    Ok(LineCredits::Credited { runs, commits })
}

/// A commit and the path in it that lines are blamed from.
type HistoryStart = (Oid, String);

/// The lines each history start holds.
fn held_lines(origins: &[LineOrigin]) -> BTreeMap<HistoryStart, BTreeSet<u32>> {
    let mut held: BTreeMap<HistoryStart, BTreeSet<u32>> = BTreeMap::new();
    for origin in origins {
        if let LineOrigin::Held { commit, path, line } = origin {
            held.entry((*commit, path.clone()))
                .or_default()
                .insert(*line);
        }
    }
    held
}

/// Who wrote the line of `origin`, from the runs git answered for its start.
fn source_of(
    origin: LineOrigin,
    answers: &BTreeMap<HistoryStart, Vec<BlameRun>>,
) -> Result<RunSource, TrunkError> {
    let (commit, path, line) = match origin {
        LineOrigin::Written(change) => return Ok(RunSource::Uncommitted { change }),
        LineOrigin::Held { commit, path, line } => (commit, path, line),
    };

    let run = answers
        .get(&(commit, path))
        .and_then(|runs| run_holding(runs, line))
        .ok_or_else(|| {
            TrunkError::new(
                Code::BlameOutput,
                format!(
                    "git blamed no line {line} at {}",
                    CommitId::from(commit).short()
                ),
            )
        })?;

    Ok(RunSource::Committed(run.into()).below(line - run.line))
}

/// The run of `runs`, in line order, that credits `line`.
fn run_holding(runs: &[BlameRun], line: u32) -> Option<&BlameRun> {
    let past = runs.partition_point(|run| run.line <= line);

    runs[..past].last().filter(|run| run.covers(line))
}

/// Adds shown `line`, written by `source`, to the run before it where the two
/// stood together in their source.
fn push(runs: &mut Vec<CreditRun>, line: u32, source: RunSource) {
    if let Some(last) = runs.last_mut()
        && last.line + last.count == line
        && last.source.below(last.count) == source
    {
        last.count += 1;
        return;
    }

    runs.push(CreditRun {
        line,
        count: 1,
        source,
    });
}

#[cfg(test)]
mod tests;
