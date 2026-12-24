use std::path::Path;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::{display_git_path, git_path};
use trunk_git::history_start::HistoryStart;
use trunk_git::shown_file::starts::{at_head, commits_below, file_history_starts};
use trunk_git::shown_file::{ShownFile, version_of};

use super::page::Page;
use super::{FileHistoryQuery, file_history, run_log};
use crate::boundary::Boundary;
use crate::shown_lines::refuse_git_dir;

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct FileStart {
    pub commit: CommitId,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_bytes: Option<Vec<u8>>,
    /// The newest change below a commit that left the file alone, and none where the
    /// side shows no commit's file.
    pub change: Option<CommitId>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Below {
    commits: Commits,
    of: Of,
}

#[derive(Debug, PartialEq, Eq)]
enum Of {
    Commit { at_head: Option<HistoryStart> },
    NoCommit,
}

#[derive(Debug, PartialEq, Eq)]
enum Commits {
    Starts(Vec<HistoryStart>),
    Candidates(Vec<HistoryStart>),
}

/// A path that is not UTF-8 has no line origin, so its candidates are the commits it
/// sits on.
///
/// # Errors
///
/// Returns `invalid_path` for a path inside Git's own directory, and the git or file
/// system error when the side cannot be read.
pub(crate) fn below(dir: &Path, shown: ShownFile, path: &[u8]) -> Result<Below, TrunkError> {
    refuse_git_dir(path)?;
    let repo = git2::Repository::open(dir)?;

    let starts = match std::str::from_utf8(path).map(|path| version_of(&repo, shown, path)) {
        Ok(Ok(Ok(version))) => file_history_starts(&version)?,
        Ok(Err(error)) if error.code != Code::NotFound => return Err(error),
        _ => Vec::new(),
    };
    let commits = if starts.is_empty() {
        Commits::Candidates(commits_below(&repo, shown, path)?)
    } else {
        Commits::Starts(starts)
    };
    let of = match shown {
        ShownFile::Commit(commit) => Of::Commit {
            at_head: at_head(&repo, commit, path)?,
        },
        _ => Of::NoCommit,
    };

    Ok(Below { commits, of })
}

/// A candidate counts where the user's git names a commit that touched the path, so a
/// removed, recreated or unreadable file still reaches its history. A commit's file is
/// read from HEAD where that history holds the commit's change, so the history is the
/// same from every commit in it.
///
/// # Errors
///
/// Returns what [`git_path`], [`Boundary::reading`], [`run_log`] and
/// [`file_history`] return.
pub(crate) async fn file_starts(dir: &Path, below: Below) -> Result<Vec<FileStart>, TrunkError> {
    let kept = match below.commits {
        Commits::Starts(starts) => starts,
        Commits::Candidates(candidates) => touched(dir, candidates).await?,
    };
    let Of::Commit { at_head } = below.of else {
        return Ok(kept.into_iter().map(|at| file_start(at, None)).collect());
    };

    let mut starts = Vec::new();
    for start in kept {
        let change = newest_change(dir, &start).await?;
        let at = match (&change, at_head.clone()) {
            (Some(change), Some(head)) if lists(dir, &head, *change).await => head,
            _ => start,
        };
        starts.push(file_start(at, change));
    }

    Ok(starts)
}

async fn newest_change(dir: &Path, start: &HistoryStart) -> Result<Option<CommitId>, TrunkError> {
    let query = FileHistoryQuery {
        start: start.clone(),
        since: None,
        page: Page { skip: 0, limit: 1 },
    };
    let history = file_history(dir, &query).await?;

    Ok(history.changes.first().map(|change| change.commit))
}

/// A history git will not read that far back lists nothing, so the caller reads from
/// the shown commit instead.
async fn lists(dir: &Path, head: &HistoryStart, change: CommitId) -> bool {
    let query = FileHistoryQuery {
        start: head.clone(),
        since: Some(change),
        page: Page {
            skip: 0,
            limit: MOST_LISTED,
        },
    };

    file_history(dir, &query)
        .await
        .is_ok_and(|history| history.changes.iter().any(|listed| listed.commit == change))
}

/// Past this the reader would scroll through more rows than the list is of use for.
const MOST_LISTED: u32 = 1000;

async fn touched(
    dir: &Path,
    candidates: Vec<HistoryStart>,
) -> Result<Vec<HistoryStart>, TrunkError> {
    let mut kept = Vec::new();
    for start in candidates {
        let boundary = Boundary::reading(dir, &start)?;
        let mut git = boundary.git();
        git.args(["-c", "log.showSignature=false"])
            .args(["log", "-1", "--format=%H"])
            .arg(start.commit.to_string())
            .arg("--")
            .arg(git_path(&start.path)?);
        if !run_log(git, &boundary).await?.trim_ascii().is_empty() {
            kept.push(start);
        }
    }

    Ok(kept)
}

fn file_start(start: HistoryStart, change: Option<CommitId>) -> FileStart {
    let (path, path_bytes) = display_git_path(&start.path);

    FileStart {
        commit: start.commit,
        path,
        path_bytes,
        change,
    }
}

#[cfg(test)]
mod tests;
