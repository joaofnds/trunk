//! Who wrote each line a view shows.
//!
//! Above the newest commit the line origin names the uncommitted change that wrote
//! a line, or the history start that holds it. Below, the user's git blames the
//! start (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use ts_rs::TS;

use git2::Oid;
use serde::Serialize;
use trunk_git::blob_reader::RevSpec;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::line_origin::{
    LineOrigin, OriginOptions, Refusal, UncommittedChange, Version, line_origins,
};
use trunk_git::press::ranges;
use trunk_git::repository::stash_position;
use trunk_git::shown_file::{ShownFile, version_of};
use trunk_review::reviewdb::minted::Provenance;

use crate::blame::{
    BlameCommit, BlameQuery, BlameRun, Credit, Detection, FileAtCommit, IgnoreLists,
    RememberedBlames,
};

/// Lines of the file one side of a view shows, numbered from 1, both ends included.
#[derive(Debug, Clone)]
pub struct CreditQuery {
    pub shown: ShownFile,
    pub path: String,
    pub lines: RangeInclusive<u32>,
    /// The id of the version the view drew, when the view knows it. A different
    /// version on disk now would credit lines the view does not show.
    pub shown_id: Option<Oid>,
    /// The whitespace setting of the diffs the view draws, so a line the view shows
    /// as unchanged keeps its credit.
    pub origin: OriginOptions,
    pub ignore_lists: IgnoreLists,
    pub detection: Detection,
}

/// Who wrote each asked line, or why no line of the file can be credited.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LineCredits {
    Credited {
        runs: Vec<CreditRun>,
        /// Each commit a run credits, by its full oid.
        commits: BTreeMap<String, BlameCommit>,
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
    Committed {
        commit: String,
        /// Where the run's first line stood in that commit.
        source_path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        source_path_bytes: Option<Vec<u8>>,
        source_line: u32,
        credit: Credit,
        /// The file as it stood in the parent the commit changed it from.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        before: Option<FileAtCommit>,
    },
    Uncommitted {
        change: UncommittedChange,
    },
}

/// What one side of a view names: a file Trunk knows the kind of, or a commit that
/// may be a stash or a review's snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Shown(ShownFile),
    Commit(Oid),
}

/// The side `side` names.
///
/// # Errors
///
/// Returns `blame_rev` for a side that shows no file, and `invalid_oid` for a
/// commit named by something that is not an object id.
pub fn side_of(side: &RevSpec) -> Result<Side, TrunkError> {
    match side {
        RevSpec::Head => Ok(Side::Shown(ShownFile::Head)),
        RevSpec::Index => Ok(Side::Shown(ShownFile::Index)),
        RevSpec::WorkingTree => Ok(Side::Shown(ShownFile::WorkingTree)),
        RevSpec::Empty => Err(TrunkError::new(
            Code::BlameRev,
            "This side of the view shows no file.",
        )),
        RevSpec::Commit { oid } => Oid::from_str(oid)
            .map(Side::Commit)
            .map_err(|_| TrunkError::new(Code::InvalidOid, format!("Not an object id: {oid}"))),
    }
}

/// The longest one press may take, its git runs together, since a served window
/// can ask for any span of any file.
pub const PRESS_DEADLINE: Duration = Duration::from_secs(30);

/// The turn presses on the repository at `dir` take, one at a time, so a served
/// window cannot start git runs without bound.
pub fn press_turn(dir: &Path) -> Arc<tokio::sync::Mutex<()>> {
    static TURNS: LazyLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> =
        LazyLock::new(Mutex::default);

    TURNS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .entry(dir.to_path_buf())
        .or_default()
        .clone()
}

/// What a view's commit side shows: a stash, a review's snapshot by its
/// `provenance` in the review store, or a commit.
///
/// # Errors
///
/// Returns the git error when the repository will not open, the stash list will
/// not read, or `oid` names no commit.
pub fn shown_commit(dir: &Path, oid: Oid, provenance: Provenance) -> Result<ShownFile, TrunkError> {
    let mut repo = git2::Repository::open(dir)?;
    if stash_position(&mut repo, oid)?.is_some() {
        return Ok(ShownFile::Stash(oid));
    }
    let commit = repo.find_commit(oid)?;

    Ok(if provenance.names_a_snapshot(&commit) {
        ShownFile::Snapshot(oid)
    } else {
        ShownFile::Commit(oid)
    })
}

/// The origin of each asked line, first line first, or why the file's lines have
/// none Trunk can name.
///
/// # Errors
///
/// Returns `version_changed` when the file differs from the version the view drew,
/// or the asked lines run past its end, and the git or file system error when the
/// side cannot be read.
pub fn origins_of(
    dir: &Path,
    query: &CreditQuery,
) -> Result<Result<Vec<LineOrigin>, Refusal>, TrunkError> {
    let shown = ShownLines {
        shown: query.shown,
        path: &query.path,
        lines: &query.lines,
        shown_id: query.shown_id,
    };
    let version = match shown.version(dir)? {
        Ok(version) => version,
        Err(refusal) => return Ok(Err(refusal)),
    };

    let (first, last) = (*query.lines.start(), *query.lines.end());
    let asked = line_origins(&version, query.origin)?
        .iter()
        .skip(first as usize - 1)
        .take((last - first + 1) as usize)
        .collect();
    Ok(Ok(asked))
}

/// Lines a view drew of one side's file, numbered from 1, both ends included.
pub struct ShownLines<'a> {
    pub shown: ShownFile,
    pub path: &'a str,
    pub lines: &'a RangeInclusive<u32>,
    /// The id of the version the view drew, when the view knows it.
    pub shown_id: Option<Oid>,
}

impl ShownLines<'_> {
    /// The version holding the lines, with every version below it, or why its
    /// lines have no origin Trunk can name.
    ///
    /// # Errors
    ///
    /// Returns `invalid_range` for lines that are no range, `invalid_path` for a
    /// path inside Git's own directory, `version_changed` when the file differs from
    /// the version the view drew or the lines run past its end, and the git or file
    /// system error when the side cannot be read.
    pub fn version(&self, dir: &Path) -> Result<Result<Version, Refusal>, TrunkError> {
        let repo = self.open(dir)?;
        let version = match version_of(&repo, self.shown, self.path)? {
            Ok(version) => version,
            Err(refusal) => return Ok(Err(refusal)),
        };
        self.check(&version)?;
        Ok(Ok(version))
    }

    fn open(&self, dir: &Path) -> Result<git2::Repository, TrunkError> {
        let (first, last) = (*self.lines.start(), *self.lines.end());
        if first == 0 || first > last {
            return Err(TrunkError::new(
                Code::InvalidRange,
                format!("Lines {first} to {last} are no range of lines."),
            ));
        }
        refuse_git_dir(self.path.as_bytes())?;
        Ok(git2::Repository::open(dir)?)
    }

    /// Refuses `version` where it is not the version the view drew, or the lines run
    /// past its end.
    fn check(&self, version: &Version) -> Result<(), TrunkError> {
        if let Some(id) = self.shown_id
            && id != version.id()?
        {
            return Err(version_changed(self.path));
        }
        if *self.lines.end() > version.line_count() {
            return Err(version_changed(self.path));
        }
        Ok(())
    }
}

/// Refuses a path inside Git's own directory, which no view shows as a file.
///
/// # Errors
///
/// Returns `invalid_path` when a component of `path` is `.git`, in any case, with
/// either slash between components.
pub fn refuse_git_dir(path: &[u8]) -> Result<(), TrunkError> {
    if path
        .split(|byte| matches!(byte, b'/' | b'\\'))
        .any(|part| part.eq_ignore_ascii_case(b".git"))
    {
        return Err(TrunkError::new(
            Code::InvalidPath,
            format!(
                "{} is inside Git's own directory.",
                trunk_git::repository::display_git_path(path).0
            ),
        ));
    }
    Ok(())
}

/// The error for a press or credit on text of `path` the view did not draw.
pub(crate) fn version_changed(path: &str) -> TrunkError {
    TrunkError::new(
        Code::VersionChanged,
        format!("{path} changed since the view drew it."),
    )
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
    for (line, origin) in (*query.lines.start()..).zip(origins) {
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

    let blamed = answers.get(&(commit, path)).map_or(&[][..], Vec::as_slice);
    answer_for(blamed, line).ok_or_else(|| {
        TrunkError::new(
            Code::BlameOutput,
            format!(
                "git blamed no line {line} at {}",
                CommitId::from(commit).short()
            ),
        )
    })?
}

/// The commit git credits with line `held` of the start it blamed, or `None` when
/// no run covers it.
fn answer_for(runs: &[BlameRun], held: u32) -> Option<Result<RunSource, TrunkError>> {
    let run = runs
        .iter()
        .find(|run| run.line <= held && held < run.line + run.count)?;
    let offset = held - run.line;
    let Some(commit) = run.commit.clone() else {
        return Some(Err(TrunkError::new(
            Code::BlameOutput,
            "git credited a committed line to no commit",
        )));
    };

    Some(Ok(RunSource::Committed {
        commit,
        source_path: run.source_path.clone(),
        source_path_bytes: run.source_path_bytes.clone(),
        source_line: run.source_line + offset,
        credit: run.credit,
        before: run.before.clone(),
    }))
}

/// Adds shown `line`, written by `source`, to the run before it where the two
/// stood together in their source.
fn push(runs: &mut Vec<CreditRun>, line: u32, source: RunSource) {
    if let Some(last) = runs.last_mut()
        && last.line + last.count == line
        && continues(&last.source, last.count, &source)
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

fn continues(run: &RunSource, count: u32, next: &RunSource) -> bool {
    match (run, next) {
        (
            RunSource::Committed {
                commit,
                source_path,
                source_path_bytes,
                source_line,
                credit,
                before,
            },
            RunSource::Committed {
                commit: next_commit,
                source_path: next_path,
                source_path_bytes: next_bytes,
                source_line: next_line,
                credit: next_credit,
                before: next_before,
            },
        ) => {
            commit == next_commit
                && source_path == next_path
                && source_path_bytes == next_bytes
                && source_line + count == *next_line
                && credit == next_credit
                && before == next_before
        }
        (
            RunSource::Uncommitted { change },
            RunSource::Uncommitted {
                change: next_change,
            },
        ) => change == next_change,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
