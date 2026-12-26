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

use crate::history_git::HistoryGit;
use crate::user_git::{ReadCommand, UserGit};
use log_records::parse_log;
use page::Page;

pub(crate) use log_records::{CommitFields, FORMAT, malformed, read_fields};

pub(crate) struct FileHistoryQuery {
    pub start: HistoryStart,
    pub page: Page,
}

pub(crate) async fn file_history(
    dir: &Path,
    query: &FileHistoryQuery,
) -> Result<FileHistory, TrunkError> {
    let newest = NewestChanges {
        start: &query.start,
        since: None,
        // `--skip` under `--follow` also counts the commits it walks and does not
        // show, so the earlier pages are read again and dropped here.
        most: query.page.read_to(),
    };

    let (changes, more) = query.page.of(newest.read(dir).await?);
    Ok(FileHistory { changes, more })
}

struct NewestChanges<'a> {
    start: &'a HistoryStart,
    /// The oldest commit looked at.
    since: Option<CommitId>,
    /// Git walks on until it has found this many, so one more than the caller needs can
    /// cost it the whole history.
    most: u64,
}

impl NewestChanges<'_> {
    async fn read(&self, dir: &Path) -> Result<Vec<FileChange>, TrunkError> {
        let path = trunk_git::git_path::git_path(&self.start.path)?;
        let history_git = HistoryGit::reading(dir, self.start).await?;
        let mut git = history_git.command();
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
            .arg(format!("--max-count={}", self.most))
            .arg(self.start.commit.to_string())
            .args(self.since.map(|oldest| format!("^{oldest}^@")))
            .arg("--")
            .arg(path);

        parse_log(&run_log(git, &history_git).await?)
    }
}

pub(crate) async fn run_log(git: UserGit, history_git: &HistoryGit) -> Result<Vec<u8>, TrunkError> {
    let output = LOG.run(git).await?;
    if !output.status.success() {
        return Err(history_git
            .refusal_of(&output, Code::FileHistoryError)
            .await);
    }

    Ok(output.stdout)
}

const LOG: ReadCommand = ReadCommand {
    name: "git log",
    failed: Code::FileHistoryError,
    timed_out: Code::FileHistoryTimeout,
};

#[derive(Debug, Default, Serialize, PartialEq, Eq, TS)]
pub(crate) struct FileHistory {
    pub changes: Vec<FileChange>,
    pub more: bool,
}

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

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Change {
    Added,
    Edited,
    ModeChanged,
    Deleted,
    Renamed(CameFrom),
    Copied(CameFrom),
    TypeChanged,
}

#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub(crate) struct CameFrom {
    pub old_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub old_path_bytes: Option<Vec<u8>>,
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
