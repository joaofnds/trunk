//! A file's history read from the user's git, following the file through its renames
//! as `git log --follow` does in their terminal
//! (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::path::Path;
use std::time::Duration;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::error::{Code, TrunkError};
use trunk_git::repository::display_git_path;

use crate::boundary::Boundary;
use crate::user_git::UserGit;

/// The changes to one file from a commit back, newest first, a page at a time.
pub struct FileHistoryQuery<'a> {
    pub commit: git2::Oid,
    pub path: &'a [u8],
    /// The oldest commit to read back to, or none to read to the file's first.
    pub since: Option<git2::Oid>,
    /// How many of the newest changes an earlier page already showed.
    pub skip: u32,
    pub limit: u32,
}

/// Reads the history `query` asks for in the repository at `dir` with the user's git.
///
/// # Errors
///
/// Returns `file_history_error` with git's reason when git will not start or refuses,
/// `file_history_timeout` when git runs past its deadline, and `file_history_output`
/// when its output breaks the format Trunk asked for. In a partial clone, returns
/// what [`Boundary::refusal_of`] names.
pub async fn file_history(
    dir: &Path,
    query: &FileHistoryQuery<'_>,
) -> Result<FileHistory, TrunkError> {
    let path = trunk_git::staging::git_path(query.path)?;
    let boundary = Boundary::reading(dir, query.commit, query.path)?;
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
        .arg(format!(
            "--max-count={}",
            u64::from(query.skip) + u64::from(query.limit) + 1
        ))
        .arg(query.commit.to_string())
        .args(query.since.map(|oldest| format!("^{oldest}^@")))
        .arg("--")
        .arg(path);

    let output = run_log(git, &boundary).await?;

    let skip = usize::try_from(query.skip).unwrap_or(usize::MAX);
    let limit = usize::try_from(query.limit).unwrap_or(usize::MAX);
    let mut changes: Vec<FileChange> = parse_log(&output)?.into_iter().skip(skip).collect();

    let more = changes.len() > limit;
    changes.truncate(limit);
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
pub async fn run_log(git: UserGit, boundary: &Boundary) -> Result<Vec<u8>, TrunkError> {
    let output = git
        .spawn()
        .map_err(|e| TrunkError::new(Code::FileHistoryError, e.to_string()))?
        .wait_bounded(DEADLINE)
        .await
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::TimedOut => TrunkError::new(
                Code::FileHistoryTimeout,
                format!(
                    "git log ran past {} seconds and was stopped.",
                    DEADLINE.as_secs()
                ),
            ),
            _ => TrunkError::new(Code::FileHistoryError, e.to_string()),
        })?;
    if !output.status.success() {
        return Err(boundary.refusal_of(&output, Code::FileHistoryError));
    }

    Ok(output.stdout)
}

const DEADLINE: Duration = Duration::from_secs(10);

/// Each commit opens with a record separator and lists its fields apart by NULs, so
/// no name or subject can be read as the start of the next. [`read_fields`] reads
/// them back.
pub const FORMAT: &str = "%x1e%H%x00%P%x00%aN%x00%aE%x00%at%x00%cN%x00%cE%x00%ct%x00%s";

/// The fields [`FORMAT`] prints for one commit, in its order.
pub type CommitFields<'a> = [&'a [u8]; 9];

/// The fields of the commit `record` starts with, after its record separator, and
/// what follows them.
///
/// # Errors
///
/// Returns `file_history_output` when `record` does not start a commit or a field
/// has no end.
pub fn read_fields(record: &[u8]) -> Result<(CommitFields<'_>, &[u8]), TrunkError> {
    let mut rest = record
        .strip_prefix(b"\x1e")
        .ok_or_else(|| malformed("a commit does not start where the last one ended"))?;
    let mut fields: CommitFields<'_> = [&[]; 9];
    for field in &mut fields {
        (*field, rest) = until_nul(rest)?;
    }

    Ok((fields, rest))
}

/// One page of a file's history.
#[derive(Debug, Default, Serialize, PartialEq, Eq, TS)]
pub struct FileHistory {
    pub changes: Vec<FileChange>,
    /// Older changes stand behind the last one, for a later page to read.
    pub more: bool,
}

/// One commit's change to the file.
#[derive(Debug, Serialize, PartialEq, Eq, TS)]
pub struct FileChange {
    pub commit: String,
    pub parents: Vec<String>,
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
pub enum Change {
    Added,
    Edited,
    /// Only the file's mode changed, as when it was made executable.
    ModeChanged,
    Deleted,
    /// The file moved here from `old_path`, and `edited` says whether its text changed
    /// in the same commit.
    Renamed {
        old_path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        old_path_bytes: Option<Vec<u8>>,
        edited: bool,
    },
    /// The file began as a copy of `old_path`, which stayed where it was.
    Copied {
        old_path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        old_path_bytes: Option<Vec<u8>>,
        edited: bool,
    },
    /// The file became a symlink or a submodule, or stopped being one.
    TypeChanged,
}

/// Reads the records `git log --raw -z` prints for [`FORMAT`].
///
/// After its fields and git's NUL, each commit holds one line of `--raw` output for the
/// followed file: its modes, blobs and status, then the path, or the old and new
/// paths of a rename or copy, each ended by a NUL.
///
/// # Errors
///
/// Returns `file_history_output` when the output breaks that format.
pub fn parse_log(output: &[u8]) -> Result<Vec<FileChange>, TrunkError> {
    let mut changes = Vec::new();
    let mut rest = output;

    while !rest.is_empty() {
        let fields;
        (fields, rest) = read_fields(rest)?;
        rest = rest
            .strip_prefix(b"\n:")
            .ok_or_else(|| malformed("a commit names no change to the file"))?;
        let (raw, after) = until_nul(rest)?;
        let (path, after) = until_nul(after)?;
        rest = after;

        let raw = Raw::parse(raw)?;
        let old_path = if matches!(raw.status, b'R' | b'C') {
            let (new_path, after) = until_nul(rest)?;
            rest = after;
            Some((path, new_path))
        } else {
            None
        };
        let (path, change) = change(&raw, path, old_path)?;
        changes.push(FileChange::new(fields, path, change)?);
    }

    Ok(changes)
}

fn until_nul(bytes: &[u8]) -> Result<(&[u8], &[u8]), TrunkError> {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| malformed("a field has no end"))?;
    Ok((&bytes[..end], &bytes[end + 1..]))
}

/// The `--raw` line before the paths: the file's mode and blob on each side, and what
/// the commit did to it.
struct Raw<'a> {
    old_blob: &'a [u8],
    new_blob: &'a [u8],
    status: u8,
}

impl<'a> Raw<'a> {
    fn parse(line: &'a [u8]) -> Result<Self, TrunkError> {
        let parts: Vec<&[u8]> = line.split(|byte| *byte == b' ').collect();
        let [_old_mode, _new_mode, old_blob, new_blob, status] = parts[..] else {
            return Err(malformed("a change line does not hold five parts"));
        };
        let status = *status
            .first()
            .ok_or_else(|| malformed("a change line names no status"))?;

        Ok(Self {
            old_blob,
            new_blob,
            status,
        })
    }

    fn edited(&self) -> bool {
        self.old_blob != self.new_blob
    }
}

/// What the `--raw` line says the commit did, and the file's path after it.
fn change<'a>(
    raw: &Raw<'_>,
    path: &'a [u8],
    renamed: Option<(&'a [u8], &'a [u8])>,
) -> Result<(&'a [u8], Change), TrunkError> {
    let (path, change) = match (raw.status, renamed) {
        (b'A', None) => (path, Change::Added),
        (b'M', None) if raw.edited() => (path, Change::Edited),
        (b'M', None) => (path, Change::ModeChanged),
        (b'D', None) => (path, Change::Deleted),
        (b'T', None) => (path, Change::TypeChanged),
        (b'R', Some((old, new))) => {
            let (old_path, old_path_bytes) = display_git_path(old);
            let edited = raw.edited();
            (
                new,
                Change::Renamed {
                    old_path,
                    old_path_bytes,
                    edited,
                },
            )
        }
        (b'C', Some((old, new))) => {
            let (old_path, old_path_bytes) = display_git_path(old);
            let edited = raw.edited();
            (
                new,
                Change::Copied {
                    old_path,
                    old_path_bytes,
                    edited,
                },
            )
        }
        (status, _) => {
            return Err(malformed(&format!(
                "a change has the unknown status {}",
                char::from(status)
            )));
        }
    };

    Ok((path, change))
}

impl FileChange {
    /// The change a commit made to the file at `path`, from the commit's fields as
    /// [`FORMAT`] printed them.
    ///
    /// # Errors
    ///
    /// Returns `file_history_output` when a time is not a number.
    pub fn new(
        [
            commit,
            parents,
            author_name,
            author_email,
            author_time,
            committer_name,
            committer_email,
            committer_time,
            summary,
        ]: CommitFields<'_>,
        path: &[u8],
        change: Change,
    ) -> Result<Self, TrunkError> {
        let text = |field: &[u8]| String::from_utf8_lossy(field).into_owned();
        let (path, path_bytes) = display_git_path(path);

        Ok(Self {
            commit: text(commit),
            parents: parents
                .split(|byte| *byte == b' ')
                .filter(|parent| !parent.is_empty())
                .map(text)
                .collect(),
            summary: text(summary),
            author_name: text(author_name),
            author_email: text(author_email),
            author_timestamp: timestamp(author_time)?,
            committer_name: text(committer_name),
            committer_email: text(committer_email),
            committer_timestamp: timestamp(committer_time)?,
            path,
            path_bytes,
            change,
        })
    }
}

fn timestamp(field: &[u8]) -> Result<i64, TrunkError> {
    std::str::from_utf8(field)
        .ok()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| {
            malformed(&format!(
                "a time is not a number: {}",
                String::from_utf8_lossy(field)
            ))
        })
}

/// The error for `git log` output that breaks the format Trunk asked for, saying
/// `what` broke it.
#[must_use]
pub fn malformed(what: &str) -> TrunkError {
    TrunkError::new(
        Code::FileHistoryOutput,
        format!("git log printed output Trunk cannot read: {what}."),
    )
}

#[cfg(test)]
mod engine_tests;

#[cfg(test)]
mod tests;
