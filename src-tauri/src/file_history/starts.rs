use std::path::Path;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::{display_git_path, git_path};
use trunk_git::history_start::HistoryStart;
use trunk_git::shown_file::starts::{at_head, commits_below, file_history_starts};
use trunk_git::shown_file::{ShownFile, version_of};

use super::{NewestChanges, run_log};
use crate::history_git::HistoryGit;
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
    starts: Starts,
    side: Side,
}

#[derive(Debug, PartialEq, Eq)]
enum Side {
    Commit { at_head: Option<HistoryStart> },
    NoCommit,
}

#[derive(Debug, PartialEq, Eq)]
enum Starts {
    Found(Vec<HistoryStart>),
    Candidates(Vec<HistoryStart>),
}

/// A path that is not UTF-8 has no line origin, so its candidates are the commits it
/// sits on.
pub(crate) fn below(dir: &Path, shown: ShownFile, path: &[u8]) -> Result<Below, TrunkError> {
    refuse_git_dir(path)?;
    let repo = git2::Repository::open(dir)?;

    let found = match std::str::from_utf8(path).map(|path| version_of(&repo, shown, path)) {
        Ok(Ok(Ok(version))) => file_history_starts(&version)?,
        Ok(Err(error)) if error.code != Code::NotFound => return Err(error),
        _ => Vec::new(),
    };
    let starts = if found.is_empty() {
        Starts::Candidates(commits_below(&repo, shown, path)?)
    } else {
        Starts::Found(found)
    };
    let side = match shown {
        ShownFile::Commit(commit) => Side::Commit {
            at_head: at_head(&repo, commit, path)?,
        },
        _ => Side::NoCommit,
    };

    Ok(Below { starts, side })
}

/// A candidate counts where the user's git names a commit that touched the path, so a
/// removed, recreated or unreadable file still reaches its history. A commit's file is
/// read from HEAD where that history holds the commit's change, so the history is the
/// same from every commit in it.
pub(crate) async fn file_starts(dir: &Path, below: Below) -> Result<Vec<FileStart>, TrunkError> {
    let kept = match below.starts {
        Starts::Found(starts) => starts,
        Starts::Candidates(candidates) => touched(dir, candidates).await?,
    };
    let Side::Commit { at_head } = below.side else {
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
    let newest = NewestChanges {
        start,
        since: None,
        most: 1,
    };

    Ok(newest.read(dir).await?.first().map(|change| change.commit))
}

/// A history git will not read that far back lists nothing, so the caller reads from
/// the shown commit instead.
async fn lists(dir: &Path, head: &HistoryStart, change: CommitId) -> bool {
    let listed = NewestChanges {
        start: head,
        since: Some(change),
        most: MOST_LISTED,
    };

    listed
        .read(dir)
        .await
        .is_ok_and(|changes| changes.iter().any(|listed| listed.commit == change))
}

const MOST_LISTED: u64 = 1000;

async fn touched(
    dir: &Path,
    candidates: Vec<HistoryStart>,
) -> Result<Vec<HistoryStart>, TrunkError> {
    let mut kept = Vec::new();
    for start in candidates {
        let history_git = HistoryGit::reading(dir, &start).await?;
        let mut git = history_git.command();
        git.args(["-c", "log.showSignature=false"])
            .args(["log", "-1", "--format=%H"])
            .arg(start.commit.to_string())
            .arg("--")
            .arg(git_path(&start.path)?);
        if !run_log(git, &history_git).await?.trim_ascii().is_empty() {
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
