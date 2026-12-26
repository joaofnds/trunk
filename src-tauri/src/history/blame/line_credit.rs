use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::history_start::HistoryStart;
use trunk_git::line_origin::{LineOrigin, Refusal, UncommittedChange};

use crate::history::blame::{
    BlameCommit, BlameQuery, BlameRun, Credit, Detection, FileAtCommit, IgnoreLists,
    RememberedBlames, ranges,
};
use crate::history::shown_lines::ShownLines;

#[derive(Debug, Clone)]
pub(crate) struct CreditQuery {
    pub shown: ShownLines,
    pub ignore_lists: IgnoreLists,
    pub detection: Detection,
}

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum LineCredits {
    Credited {
        runs: Vec<CreditRun>,
        commits: BTreeMap<CommitId, BlameCommit>,
    },
    Refused {
        reason: Refusal,
    },
}

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct CreditRun {
    /// The run's first line in the shown file, numbered from 1.
    pub line: u32,
    pub count: u32,
    #[serde(flatten)]
    pub source: RunSource,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum RunSource {
    Committed(CommittedLines),
    Uncommitted { change: UncommittedChange },
}

impl RunSource {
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

#[derive(Debug, Clone, Serialize, PartialEq, Eq, TS)]
pub(crate) struct CommittedLines {
    pub commit: CommitId,
    pub source_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source_path_bytes: Option<Vec<u8>>,
    pub source_line: u32,
    pub credit: Credit,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub before: Option<FileAtCommit>,
}

impl From<&BlameRun> for CommittedLines {
    fn from(run: &BlameRun) -> Self {
        Self {
            commit: run.commit,
            source_path: run.source_path.text.clone(),
            source_path_bytes: run.source_path.bytes.clone(),
            source_line: run.source_line,
            credit: run.credit,
            before: run.before.clone(),
        }
    }
}

pub(crate) async fn credit(
    remembered: &RememberedBlames,
    dir: &Path,
    query: &CreditQuery,
    origins: Vec<LineOrigin>,
) -> Result<LineCredits, TrunkError> {
    let mut commits = BTreeMap::new();
    let mut answers = BTreeMap::new();
    for (start, lines) in held_lines(&origins) {
        let blamed = remembered
            .blame(
                dir,
                &BlameQuery {
                    start: start.clone(),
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
    for (line, origin) in (query.shown.lines.first()..).zip(origins) {
        push(&mut runs, line, source_of(origin, &answers)?);
    }

    Ok(LineCredits::Credited { runs, commits })
}

fn held_lines(origins: &[LineOrigin]) -> BTreeMap<HistoryStart, BTreeSet<u32>> {
    let mut held: BTreeMap<HistoryStart, BTreeSet<u32>> = BTreeMap::new();
    for origin in origins {
        if let LineOrigin::Held { start, line } = origin {
            held.entry(start.clone()).or_default().insert(*line);
        }
    }

    held
}

fn source_of(
    origin: LineOrigin,
    answers: &BTreeMap<HistoryStart, Vec<BlameRun>>,
) -> Result<RunSource, TrunkError> {
    let (start, line) = match origin {
        LineOrigin::Written(change) => return Ok(RunSource::Uncommitted { change }),
        LineOrigin::Held { start, line } => (start, line),
    };

    let run = answers
        .get(&start)
        .and_then(|runs| run_holding(runs, line))
        .ok_or_else(|| {
            TrunkError::new(
                Code::BlameOutput,
                format!("git blamed no line {line} at {}", start.commit.short()),
            )
        })?;

    Ok(RunSource::Committed(run.into()).below(line - run.line))
}

/// The run of `runs`, in line order, that credits `line`.
fn run_holding(runs: &[BlameRun], line: u32) -> Option<&BlameRun> {
    let past = runs.partition_point(|run| run.line <= line);

    runs[..past].last().filter(|run| run.covers(line))
}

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
