//! What a press on a view's lines follows: the uncommitted changes the line origin
//! walks above the newest commit, and the history starts below it that the user's
//! git reads from.

use std::ops::RangeInclusive;
use std::path::Path;
use ts_rs::TS;

use git2::Oid;
use serde::{Deserialize, Serialize};
use trunk_git::error::{Code, TrunkError};
use trunk_git::line_origin::{OriginOptions, Refusal, UncommittedChange};
use trunk_git::press::{Press, PressStart, press};
use trunk_git::repository::display_git_path;
use trunk_git::shown_file::{ShownFile, commits_below, file_at_head, version_of};
use trunk_git::staging::git_path;

use crate::boundary::Boundary;
use crate::file_history::{FileHistoryQuery, file_history, run_log};
use crate::line_credit::{ShownLines, refuse_git_dir};

/// A press on lines of the file one side of a view shows.
#[derive(Debug, Clone)]
pub struct PressQuery {
    pub shown: ShownFile,
    pub path: String,
    pub lines: RangeInclusive<u32>,
    /// The id of the version the view drew, when the view knows it.
    pub shown_id: Option<Oid>,
    /// The whitespace setting of the diffs the view draws.
    pub origin: OriginOptions,
}

/// What a press follows, or why the file's lines have no origin Trunk can name.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum HistoryPress {
    Pressed {
        steps: Vec<ShownStep>,
        starts: Vec<ShownStart>,
    },
    Refused {
        reason: Refusal,
    },
}

/// A change a press passed through. The view names it and lists none of its hunks,
/// since the change's own diff shows them.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub struct ShownStep {
    pub change: UncommittedChange,
}

/// A commit's file a press reached, with the block of its lines the press follows, or
/// none where it was reached only between two lines.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub struct ShownStart {
    pub commit: String,
    pub path: String,
    pub lines: Option<LineSpan>,
}

impl From<PressStart> for ShownStart {
    fn from(start: PressStart) -> Self {
        Self {
            commit: start.commit.to_string(),
            path: start.path,
            lines: start.lines.map(|lines| LineSpan {
                first: *lines.start(),
                last: *lines.end(),
            }),
        }
    }
}

/// A run of a file's lines, numbered from 1, the first and the last included.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
pub struct LineSpan {
    pub first: u32,
    pub last: u32,
}

/// The press `query` asks for in the repository at `dir`.
///
/// # Errors
///
/// Returns what [`ShownLines::version`] and [`press`] return.
pub fn press_of(dir: &Path, query: &PressQuery) -> Result<HistoryPress, TrunkError> {
    let shown = ShownLines {
        shown: query.shown,
        path: &query.path,
        lines: &query.lines,
        shown_id: query.shown_id,
    };
    match shown.version(dir)? {
        Ok(version) => {
            let press = press(&version, query.lines.clone(), query.origin)?;
            Ok(pressed(press))
        }
        Err(reason) => Ok(HistoryPress::Refused { reason }),
    }
}

fn pressed(press: Press) -> HistoryPress {
    HistoryPress::Pressed {
        steps: press
            .steps
            .into_iter()
            .map(|step| ShownStep {
                change: step.change,
            })
            .collect(),
        starts: press.starts.into_iter().map(Into::into).collect(),
    }
}

/// A commit's file File history reads from.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub struct FileStart {
    pub commit: String,
    pub path: String,
    /// The path as git holds it, where it is not UTF-8.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_bytes: Option<Vec<u8>>,
    /// The change of that history the shown commit made, or the newest one below a
    /// commit that left the file alone. None where the side shows no commit's file.
    pub change: Option<String>,
}

/// What a shown file sits on, for the user's git to check.
#[derive(Debug, PartialEq, Eq)]
pub struct Below {
    commits: Commits,
    /// The file on HEAD, where the side shows an older commit's.
    at_head: Option<(Oid, Vec<u8>)>,
    of_commit: bool,
}

/// The starts of a shown file's lines in the line origin's chain, or, where none
/// holds a line, the commits it sits on, each at the path the file pairs with there.
#[derive(Debug, PartialEq, Eq)]
enum Commits {
    Starts(Vec<(Oid, Vec<u8>)>),
    Candidates(Vec<(Oid, Vec<u8>)>),
}

/// What File history of `path`, as `shown` shows it, reads from. A path that is not
/// UTF-8 has no line origin, so its candidates are the commits it sits on.
///
/// # Errors
///
/// Returns `invalid_path` for a path inside Git's own directory, and the git or file
/// system error when the side cannot be read.
pub fn below(dir: &Path, shown: ShownFile, path: &[u8]) -> Result<Below, TrunkError> {
    refuse_git_dir(path)?;
    let repo = git2::Repository::open(dir)?;

    let starts = match std::str::from_utf8(path).map(|path| version_of(&repo, shown, path)) {
        Ok(Ok(Ok(version))) => trunk_git::press::file_history_starts(&version)?,
        Ok(Err(error)) if error.code != Code::NotFound => return Err(error),
        _ => Vec::new(),
    };
    let commits = if starts.is_empty() {
        Commits::Candidates(commits_below(&repo, shown, path)?)
    } else {
        Commits::Starts(
            starts
                .into_iter()
                .map(|(commit, path)| (commit, path.into_bytes()))
                .collect(),
        )
    };
    let at_head = match shown {
        ShownFile::Commit(commit) => file_at_head(&repo, commit, path)?,
        _ => None,
    };

    Ok(Below {
        commits,
        at_head,
        of_commit: matches!(shown, ShownFile::Commit(_)),
    })
}

/// The starts File history reads from.
///
/// They are the line origin's, or each candidate where the user's git names a
/// commit that touched the path, so a removed, recreated or unreadable file still
/// reaches its history. A commit's file is read from HEAD where that history holds
/// the commit's change, so the history is the same from every commit in it. An
/// empty list means nothing below was ever committed.
///
/// # Errors
///
/// Returns what [`git_path`], [`Boundary::reading`], [`run_log`] and
/// [`file_history`] return.
pub async fn file_starts(dir: &Path, below: Below) -> Result<Vec<FileStart>, TrunkError> {
    let kept = match below.commits {
        Commits::Starts(starts) => starts,
        Commits::Candidates(candidates) => touched(dir, candidates).await?,
    };
    if !below.of_commit {
        return Ok(kept.into_iter().map(|at| file_start(at, None)).collect());
    }

    let mut starts = Vec::new();
    for (commit, path) in kept {
        let change = newest_change(dir, commit, &path).await?;
        let at = match (&change, below.at_head.clone()) {
            (Some(change), Some(head)) if lists(dir, &head, *change).await => head,
            _ => (commit, path),
        };
        starts.push(file_start(at, change));
    }
    Ok(starts)
}

/// The newest change File history of `path` lists from `commit` back.
async fn newest_change(dir: &Path, commit: Oid, path: &[u8]) -> Result<Option<Oid>, TrunkError> {
    let query = FileHistoryQuery {
        commit,
        path,
        since: None,
        skip: 0,
        limit: 1,
    };
    let history = file_history(dir, &query).await?;

    history
        .changes
        .first()
        .map(|change| Oid::from_str(&change.commit).map_err(TrunkError::from))
        .transpose()
}

/// Whether File history from `head` lists `change`. A history git will not read that
/// far back lists nothing, so the caller reads from the shown commit instead.
async fn lists(dir: &Path, (head, path): &(Oid, Vec<u8>), change: Oid) -> bool {
    let query = FileHistoryQuery {
        commit: *head,
        path,
        since: Some(change),
        skip: 0,
        limit: MOST_LISTED,
    };
    let change = change.to_string();

    file_history(dir, &query)
        .await
        .is_ok_and(|history| history.changes.iter().any(|listed| listed.commit == change))
}

/// How many changes newer than the shown commit's the history reads to reach it. Past
/// that the reader would scroll through more rows than the list is of use for.
const MOST_LISTED: u32 = 1000;

/// Each candidate where the user's git names a commit that touched the path.
async fn touched(
    dir: &Path,
    candidates: Vec<(Oid, Vec<u8>)>,
) -> Result<Vec<(Oid, Vec<u8>)>, TrunkError> {
    let mut kept = Vec::new();
    for (commit, path) in candidates {
        let boundary = Boundary::reading(dir, commit, &path)?;
        let mut git = boundary.git();
        git.args(["-c", "log.showSignature=false"])
            .args(["log", "-1", "--format=%H"])
            .arg(commit.to_string())
            .arg("--")
            .arg(git_path(&path)?);
        if !run_log(git, &boundary).await?.trim_ascii().is_empty() {
            kept.push((commit, path));
        }
    }
    Ok(kept)
}

fn file_start((commit, path): (Oid, Vec<u8>), change: Option<Oid>) -> FileStart {
    let (path, path_bytes) = display_git_path(&path);
    FileStart {
        commit: commit.to_string(),
        path,
        path_bytes,
        change: change.map(|change| change.to_string()),
    }
}

#[cfg(test)]
mod tests;
