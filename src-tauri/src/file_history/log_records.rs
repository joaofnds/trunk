//! The records Trunk asks `git log` to print, and what each says a commit did.

use trunk_git::commit_id::CommitId;
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::display_git_path;

use super::{CameFrom, Change, FileChange};

/// Each commit opens with a record separator and lists its fields apart by NULs, so
/// no name or subject can be read as the start of the next. [`read_fields`] reads
/// them back.
pub(crate) const FORMAT: &str = "%x1e%H%x00%P%x00%aN%x00%aE%x00%at%x00%cN%x00%cE%x00%ct%x00%s";

/// The fields [`FORMAT`] prints for one commit, in its order.
pub(crate) type CommitFields<'a> = [&'a [u8]; 9];

/// The fields of the commit `record` starts with, after its record separator, and
/// what follows them.
///
/// # Errors
///
/// Returns `file_history_output` when `record` does not start a commit or a field
/// has no end.
pub(crate) fn read_fields(record: &[u8]) -> Result<(CommitFields<'_>, &[u8]), TrunkError> {
    let mut rest = record
        .strip_prefix(b"\x1e")
        .ok_or_else(|| malformed("a commit does not start where the last one ended"))?;
    let mut fields: CommitFields<'_> = [&[]; 9];
    for field in &mut fields {
        (*field, rest) = until_nul(rest)?;
    }

    Ok((fields, rest))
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
pub(crate) fn parse_log(output: &[u8]) -> Result<Vec<FileChange>, TrunkError> {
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
        let paths = if matches!(raw.status, b'R' | b'C') {
            let (new, after) = until_nul(rest)?;
            rest = after;
            Paths::Moved { old: path, new }
        } else {
            Paths::Kept(path)
        };
        let (path, change) = change(&raw, paths)?;
        changes.push(FileChange::new(fields, path, change)?);
    }

    Ok(changes)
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

/// The paths a `--raw` line names: one, or the old and the new of a rename or a copy.
enum Paths<'a> {
    Kept(&'a [u8]),
    Moved { old: &'a [u8], new: &'a [u8] },
}

/// What the commit did to the file, by its `--raw` line, and the file's path after it.
fn change<'a>(raw: &Raw<'_>, paths: Paths<'a>) -> Result<(&'a [u8], Change), TrunkError> {
    let edited = raw.edited();

    let (path, change) = match (raw.status, paths) {
        (b'A', Paths::Kept(path)) => (path, Change::Added),
        (b'M', Paths::Kept(path)) if edited => (path, Change::Edited),
        (b'M', Paths::Kept(path)) => (path, Change::ModeChanged),
        (b'D', Paths::Kept(path)) => (path, Change::Deleted),
        (b'T', Paths::Kept(path)) => (path, Change::TypeChanged),
        (b'R', Paths::Moved { old, new }) => (new, Change::Renamed(CameFrom::path(old, edited))),
        (b'C', Paths::Moved { old, new }) => (new, Change::Copied(CameFrom::path(old, edited))),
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
    pub(crate) fn new(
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
            commit: commit_id(commit)?,
            parents: parents
                .split(|byte| *byte == b' ')
                .filter(|parent| !parent.is_empty())
                .map(commit_id)
                .collect::<Result<_, _>>()?,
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

fn commit_id(field: &[u8]) -> Result<CommitId, TrunkError> {
    std::str::from_utf8(field)
        .ok()
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| {
            malformed(&format!(
                "a commit is named by no id: {}",
                String::from_utf8_lossy(field)
            ))
        })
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
pub(crate) fn malformed(what: &str) -> TrunkError {
    TrunkError::new(
        Code::FileHistoryOutput,
        format!("git log printed output Trunk cannot read: {what}."),
    )
}

fn until_nul(bytes: &[u8]) -> Result<(&[u8], &[u8]), TrunkError> {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| malformed("a field has no end"))?;
    Ok((&bytes[..end], &bytes[end + 1..]))
}

#[cfg(test)]
mod tests;
