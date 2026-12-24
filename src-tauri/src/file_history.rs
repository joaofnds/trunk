//! A file's history read from the user's git, following the file through its renames
//! as `git log --follow` does in their terminal
//! (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

pub(crate) mod line_history;
mod log_records;
pub(crate) mod page;
pub(crate) mod press;
pub(crate) mod starts;

use std::path::Path;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::display_git_path;
use trunk_git::history_start::HistoryStart;

use crate::boundary::{Boundary, ReadCommand};
use crate::user_git::UserGit;
use log_records::parse_log;
use page::Page;

pub(crate) use log_records::{CommitFields, FORMAT, malformed, read_fields};

/// The changes to one file from a commit back, newest first, a page at a time.
pub(crate) struct FileHistoryQuery {
    pub start: HistoryStart,
    /// The oldest commit to read back to, or none to read to the file's first.
    pub since: Option<CommitId>,
    pub page: Page,
}

/// Reads the history `query` asks for in the repository at `dir` with the user's git.
///
/// # Errors
///
/// Returns `file_history_error` with git's reason when git will not start or refuses,
/// `file_history_timeout` when git runs past its deadline, and `file_history_output`
/// when its output breaks the format Trunk asked for. In a partial clone, returns
/// what [`Boundary::refusal_of`] names.
pub(crate) async fn file_history(
    dir: &Path,
    query: &FileHistoryQuery,
) -> Result<FileHistory, TrunkError> {
    let path = trunk_git::git_path::git_path(&query.start.path)?;
    let boundary = Boundary::reading(dir, &query.start)?;
    let mut git = boundary.git();
    // A signature printed into the log, or a first commit shown without its change,
    // would break the records Trunk reads.
    git.args(["-c", "log.showSignature=false"])
        .args(["-c", "log.showRoot=true"])
        .args(["log", "--follow"])
        .args([
            "--raw",
            "--no-abbrev",
            "-z",
            "--no-color",
            "--encoding=UTF-8",
        ])
        .arg(format!("--format={FORMAT}"))
        // `--skip` under `--follow` also counts the commits it walks and does not
        // show, so the earlier pages are read again and dropped here.
        .arg(format!("--max-count={}", query.page.read_to()))
        .arg(query.start.commit.to_string())
        .args(query.since.map(|oldest| format!("^{oldest}^@")))
        .arg("--")
        .arg(path);

    let output = run_log(git, &boundary).await?;

    let (changes, more) = query.page.of(parse_log(&output)?);
    Ok(FileHistory { changes, more })
}

/// What `git` printed, once it exits within its deadline.
///
/// # Errors
///
/// Returns `file_history_error` with git's reason when git will not start or refuses,
/// `needs_newer_git` when `boundary` is a partial clone's and git cannot run without
/// fetching, `not_downloaded` when it needed an object the clone has not fetched, and
/// `file_history_timeout` when git runs past its deadline.
pub(crate) async fn run_log(git: UserGit, boundary: &Boundary) -> Result<Vec<u8>, TrunkError> {
    let output = LOG.run(git).await?;
    if !output.status.success() {
        return Err(boundary.refusal_of(&output, Code::FileHistoryError));
    }

    Ok(output.stdout)
}

const LOG: ReadCommand = ReadCommand {
    name: "git log",
    failed: Code::FileHistoryError,
    timed_out: Code::FileHistoryTimeout,
};

/// One page of a file's history.
#[derive(Debug, Default, Serialize, PartialEq, Eq, TS)]
pub(crate) struct FileHistory {
    pub changes: Vec<FileChange>,
    /// Older changes stand behind the last one, for a later page to read.
    pub more: bool,
}

/// One commit's change to the file.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct FileChange {
    pub commit: CommitId,
    pub parents: Vec<CommitId>,
    pub summary: String,
    pub author_name: String,
    pub author_email: String,
    pub author_timestamp: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_timestamp: i64,
    /// The file's path after the change, or the path a deletion removed.
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_bytes: Option<Vec<u8>>,
    #[serde(flatten)]
    pub change: Change,
}

/// What the commit did to the file.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Change {
    Added,
    Edited,
    /// Only the file's mode changed, as when it was made executable.
    ModeChanged,
    Deleted,
    /// The file moved here from another path.
    Renamed(CameFrom),
    /// The file began as a copy of another, which stayed where it was.
    Copied(CameFrom),
    /// The file became a symlink or a submodule, or stopped being one.
    TypeChanged,
}

/// The path a renamed or copied file came from.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct CameFrom {
    pub old_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old_path_bytes: Option<Vec<u8>>,
    /// Whether the file's text changed in the same commit.
    pub edited: bool,
}

impl CameFrom {
    #[must_use]
    pub(crate) fn path(old: &[u8], edited: bool) -> Self {
        let (old_path, old_path_bytes) = display_git_path(old);

        Self {
            old_path,
            old_path_bytes,
            edited,
        }
    }
}

#[cfg(test)]
mod engine_tests;
