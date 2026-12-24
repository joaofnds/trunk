//! Blame read from the user's git, so it honors their ignore list, mailmap and marking
//! settings as their terminal does
//! (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use ts_rs::TS;

use serde::{Deserialize, Serialize};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::history_start::HistoryStart;

use crate::boundary::{Boundary, ReadCommand};
use crate::user_git::refusal;

pub(crate) mod line_credit;
mod porcelain;
mod ranges;
mod remembered;
mod runs;
mod settings;

pub(crate) use ranges::ranges;
pub(crate) use remembered::RememberedBlames;
pub(crate) use runs::{Blame, BlameCommit, BlameRun, Credit, FileAtCommit};

/// Lines of a file as one commit holds it, numbered from 1, each range with both
/// ends included.
pub(crate) struct BlameQuery {
    pub start: HistoryStart,
    pub lines: Vec<RangeInclusive<u32>>,
    pub ignore_lists: IgnoreLists,
    pub detection: Detection,
}

/// The changes blame looks past to the commit that wrote a line's text, each off as
/// in a plain `git blame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Detection {
    /// Changes that only changed whitespace (`-w`).
    pub ignore_whitespace: bool,
    /// Lines moved or copied within the file (`-M`).
    pub moves: bool,
    /// Lines moved or copied from other files the same commit changed (`-C`).
    pub copies: bool,
}

/// Whether blame passes over the commits the repository's ignore lists name.
///
/// A line such a commit changed is credited to the commit before it. The lists are the
/// ones the user's git configuration names in `blame.ignoreRevsFile`, and the root
/// `.git-blame-ignore-revs`, which GitHub applies and git reads only where configured to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum IgnoreLists {
    Applied,
    LeftOut,
}

/// The list at the root of the repository at `dir`, where it has one.
fn root_list(dir: &Path) -> Result<Option<PathBuf>, TrunkError> {
    let repo = git2::Repository::open(dir)?;

    Ok(repo
        .workdir()
        .map(|root| root.join(ROOT_LIST))
        .filter(|list| list.is_file()))
}

/// Blames `query` in the repository at `dir` with the user's git, so their mailmap
/// and ignore lists apply.
///
/// # Errors
///
/// Returns `blame_ignore_list` with git's reason when git refuses an ignore list and
/// blames without them, `needs_newer_git` when a partial clone needs a flag the
/// user's git lacks, `not_downloaded` when it lacks an object the blame reads,
/// `blame_error` with git's reason when git will not start or
/// refuses otherwise, `blame_timeout` when git runs past its deadline, and
/// `blame_output` when its output breaks the porcelain format.
pub(crate) async fn blame(dir: &Path, query: &BlameQuery) -> Result<Blame, TrunkError> {
    let path = trunk_git::git_path::git_path(&query.start.path)?;
    let boundary = Boundary::reading(dir, &query.start)?;

    let output = run(dir, &boundary, query, path, query.ignore_lists).await?;
    if output.status.success() {
        let mut blame = porcelain::parse(&output.stdout)?;
        blame.mark_edges(&shallow_edges(dir)?);

        return Ok(blame);
    }

    let reason = refusal(&output);
    let lists_refused = query.ignore_lists == IgnoreLists::Applied
        && run(dir, &boundary, query, path, IgnoreLists::LeftOut)
            .await
            .is_ok_and(|output| output.status.success());
    if lists_refused {
        return Err(TrunkError::new(Code::BlameIgnoreList, reason));
    }

    Err(boundary.refusal_of(&output, Code::BlameError))
}

/// The commits a shallow clone holds without their parents, which git does not mark
/// under `--root`.
fn shallow_edges(dir: &Path) -> Result<Vec<CommitId>, TrunkError> {
    let repo = git2::Repository::open(dir)?;
    if !repo.is_shallow() {
        return Ok(Vec::new());
    }

    let edges = std::fs::read_to_string(repo.commondir().join("shallow"))
        .map_err(|error| TrunkError::new(Code::BlameError, error.to_string()))?;

    edges.lines().map(str::parse).collect()
}

/// Runs git blame for `query`, with the repository's ignore lists or without them.
async fn run(
    dir: &Path,
    boundary: &Boundary,
    query: &BlameQuery,
    path: &Path,
    ignore_lists: IgnoreLists,
) -> Result<std::process::Output, TrunkError> {
    let mut git = boundary.git();
    // Without the markers a run cannot say an ignored commit moved its credit, and
    // without `--root` the first commit reads as the edge of history.
    git.args(["-c", "blame.markIgnoredLines=true"])
        .args(["-c", "blame.markUnblamableLines=true"])
        .args(["blame", "--porcelain", "--root", "--no-textconv"]);
    for lines in &query.lines {
        git.arg(format!("-L{},{}", lines.start(), lines.end()));
    }
    if query.detection.ignore_whitespace {
        git.arg("-w");
    }
    if query.detection.moves {
        git.arg("-M");
    }
    if query.detection.copies {
        git.arg("-C");
    }
    match ignore_lists {
        IgnoreLists::Applied => {
            if let Some(root) = root_list(dir)? {
                git.arg("--ignore-revs-file").arg(root);
            }
        }
        IgnoreLists::LeftOut => {
            git.arg("--no-ignore-revs-file");
        }
    }
    git.arg(query.start.commit.to_string()).arg("--").arg(path);

    BLAME.run(git).await
}

const BLAME: ReadCommand = ReadCommand {
    name: "git blame",
    failed: Code::BlameError,
    timed_out: Code::BlameTimeout,
};

/// The list GitHub reads from the root of a repository.
const ROOT_LIST: &str = ".git-blame-ignore-revs";

#[cfg(test)]
mod tests;
