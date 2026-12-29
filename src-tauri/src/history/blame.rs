//! Blame read from the user's git, so it honors their ignore list, mailmap and marking
//! settings as their terminal does
//! (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

pub(crate) mod line_credit;
mod porcelain;
mod ranges;
mod remembered;
mod runs;
mod settings;

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::history_start::HistoryStart;
use ts_rs::TS;

use crate::history::git::HistoryGit;
use crate::off_the_runtime::off_the_runtime;
use crate::user_git::{ReadCommand, refusal};

pub(crate) use ranges::ranges;
pub(crate) use remembered::RememberedBlames;
pub(crate) use runs::{Blame, BlameCommit, BlameRun, Credit, FileAtCommit};
pub(crate) use settings::{BlameSettingsVersion, settings_version};

/// Numbered from 1, each range with both ends included.
pub(crate) struct BlameQuery {
    pub start: HistoryStart,
    pub lines: Vec<RangeInclusive<u32>>,
    pub ignore_lists: IgnoreLists,
    pub detection: Detection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Detection {
    pub ignore_whitespace: bool,
    pub moves: bool,
    pub copies: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum IgnoreLists {
    Applied,
    LeftOut,
}

pub(crate) async fn blame(dir: &Path, query: &BlameQuery) -> Result<Blame, TrunkError> {
    let path = query.start.path.as_path()?;
    let history_git = HistoryGit::reading(dir, &query.start).await?;

    let output = run(dir, &history_git, query, path, query.ignore_lists).await?;
    if output.status.success() {
        let dir = dir.to_path_buf();
        return off_the_runtime(move || {
            let mut blame = porcelain::parse(&output.stdout)?;
            blame.mark_edges(&shallow_edges(&dir)?);

            Ok(blame)
        })
        .await;
    }

    let reason = refusal(&output);
    let lists_refused = query.ignore_lists == IgnoreLists::Applied
        && run(dir, &history_git, query, path, IgnoreLists::LeftOut)
            .await
            .is_ok_and(|output| output.status.success());
    if lists_refused {
        return Err(TrunkError::new(Code::BlameIgnoreList, reason));
    }

    Err(history_git.refusal_of(&output, Code::BlameError).await)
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

async fn run(
    dir: &Path,
    history_git: &HistoryGit,
    query: &BlameQuery,
    path: &Path,
    ignore_lists: IgnoreLists,
) -> Result<std::process::Output, TrunkError> {
    let mut git = history_git.command();
    // Without the markers a run cannot say an ignored commit moved its credit, and
    // without `--root` the first commit reads as the edge of history.
    git.args(["-c", "blame.markIgnoredLines=true"])
        .args(["-c", "blame.markUnblamableLines=true"])
        .args(["blame", "--porcelain", "--root", "--no-textconv"])
        .arg("--encoding=UTF-8");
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
            let dir = dir.to_path_buf();
            if let Some(root) = off_the_runtime(move || root_list(&dir)).await? {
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

fn root_list(dir: &Path) -> Result<Option<PathBuf>, TrunkError> {
    let repo = git2::Repository::open(dir)?;

    Ok(repo
        .workdir()
        .map(|root| root.join(ROOT_LIST))
        .filter(|list| list.is_file()))
}

const BLAME: ReadCommand = ReadCommand {
    name: "git blame",
    failed: Code::BlameError,
    timed_out: Code::BlameTimeout,
};

/// The list GitHub reads from the root of a repository.
const ROOT_LIST: &str = ".git-blame-ignore-revs";

#[cfg(test)]
mod test_blames;
#[cfg(test)]
mod tests;
