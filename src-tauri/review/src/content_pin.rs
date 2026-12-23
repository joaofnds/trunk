//! The block of text a comment on the working tree's own file is anchored by.

use serde::{Deserialize, Serialize};
use trunk_git::blob_reader::{
    WorkingTreeFile, read_tracked_working_tree_file, read_working_tree_file_without_links,
};
use trunk_git::error::{Code, TrunkError};
use ts_rs::TS;

use crate::target::Scope;

/// Where a current-file thread is anchored: the block of the working-tree file
/// the user selected, and which occurrence of it they picked.
///
/// There is no commit oid. That is the point of the content pin: a current-file
/// comment writes nothing into the repository, so it cannot name a commit and
/// must find its lines by searching the file.
///
/// `ordinal` is a display hint only, deciding which occurrence to render
/// against. Staleness is block presence alone, so keying it on the ordinal
/// would mark a thread stale when an EARLIER twin is deleted, which the
/// ratified rule forbids.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct ContentPin {
    pub file_path: String,
    pub block: String,
    pub ordinal: u32,
    pub start_line: u32,
    pub end_line: u32,
}

/// What of a file a comment on it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    WholeFile,
    /// 1-based and inclusive.
    Lines {
        start: u32,
        end: u32,
    },
}

impl Selection {
    pub(crate) const fn scope(self) -> Scope {
        match self {
            Self::WholeFile => Scope::WholeFile,
            Self::Lines { .. } => Scope::Lines,
        }
    }
}

/// The content pin for `selection` in the tracked file at `file_path`, as the working
/// tree has it.
///
/// # Errors
///
/// Returns `not_found` when the file will not read, is not tracked, is binary by the
/// rule the current-file view applies or is not UTF-8, which that view decodes lossily,
/// and what [`of_lines`] returns for a range.
pub fn of_tracked_file(
    repo: &git2::Repository,
    file_path: &str,
    selection: Selection,
) -> Result<ContentPin, TrunkError> {
    let not_text = || TrunkError::new(Code::NotFound, format!("{file_path} is not text"));
    let text = match read_tracked_working_tree_file(repo, file_path)? {
        WorkingTreeFile::Binary { .. } => return Err(not_text()),
        WorkingTreeFile::Text(bytes) => String::from_utf8(bytes).map_err(|_| not_text())?,
    };

    match selection {
        Selection::WholeFile => Ok(of_file(&text, file_path)),
        Selection::Lines { start, end } => of_lines(&text, file_path, start, end),
    }
}

/// The text of the working file at `file_path`, or none when no text file stands there: it
/// is missing, or a link stands anywhere on its path, since that path is stored text, or it
/// is not UTF-8.
///
/// # Errors
///
/// Returns `io_error` when the file is there and will not read.
pub(crate) fn text_of(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<Option<String>, TrunkError> {
    match read_working_tree_file_without_links(repo, file_path) {
        Ok(WorkingTreeFile::Text(bytes)) => Ok(String::from_utf8(bytes).ok()),
        Err(unreadable) if unreadable.code == Code::IoError => Err(unreadable),
        Ok(WorkingTreeFile::Binary { .. }) | Err(_) => Ok(None),
    }
}

/// The content pin for the whole of `text`. The block is the file byte for
/// byte, so the comment goes stale on any edit, a final newline or a line
/// ending included.
#[must_use]
pub fn of_file(text: &str, file_path: &str) -> ContentPin {
    let lines = normalize_endings(text).lines().count();

    ContentPin {
        file_path: file_path.to_string(),
        block: text.to_string(),
        ordinal: 0,
        start_line: 1,
        end_line: u32::try_from(lines).unwrap_or(u32::MAX).max(1),
    }
}

/// The content pin for a line range of `text`, 1-based and inclusive.
///
/// The block is the file's own lines, so it matches itself, and the ordinal is
/// which occurrence of that block this range is. Without the ordinal a thread
/// on the second of two identical blocks would render against the first.
///
/// # Errors
///
/// Returns `invalid_range` when the range is empty or names lines the file does
/// not have.
pub fn of_lines(
    text: &str,
    file_path: &str,
    start_line: u32,
    end_line: u32,
) -> Result<ContentPin, TrunkError> {
    let normalized = normalize_endings(text);
    let lines: Vec<&str> = normalized.lines().collect();
    let (first, last) = (start_line as usize, end_line as usize);
    if first == 0 || first > last || last > lines.len() {
        return Err(TrunkError::new(
            Code::InvalidRange,
            format!("{file_path} has no lines {start_line}..{end_line}"),
        ));
    }

    let block = lines[first - 1..last].join("\n");
    // A selection of nothing but blank lines has no content to find, so the
    // thread would read stale from the moment it was written, on a file nobody
    // touched, and no edit could ever clear it. Refusing at the pin is the only
    // place that can say so; by the time it is a row it is indistinguishable
    // from a block the file has lost.
    if block.trim().is_empty() {
        return Err(TrunkError::new(
            Code::InvalidRange,
            format!("{file_path} lines {start_line}..{end_line} hold nothing to pin"),
        ));
    }

    let ordinal = occurrences(&lines, &block)
        .iter()
        .position(|&start| start == first - 1)
        .and_then(|i| u32::try_from(i).ok())
        .unwrap_or(0);

    Ok(ContentPin {
        file_path: file_path.to_string(),
        block,
        ordinal,
        start_line,
        end_line,
    })
}

/// Whether the block occurs anywhere in the file.
///
/// That is the whole staleness rule, and what the orphan classifier asks too.
/// The ordinal plays no part: keying presence on it would mark a thread stale
/// when an earlier twin is deleted.
#[must_use]
pub fn occurs(text: &str, block: &str) -> bool {
    find(text, block, 0).is_some()
}

/// The 1-based line the `ordinal`-th occurrence of `block` starts on, or `None`
/// when the block occurs nowhere in the file.
///
/// `None` is the whole staleness rule for a current-file thread: block presence
/// alone. An occurrence surviving anywhere keeps the thread fresh, so deleting
/// the very lines the user anchored to raises no marker while a byte-identical
/// twin remains, since the comment still shows against text it truthfully
/// describes.
///
/// Fewer occurrences than the ordinal renders at the last one. The ordinal is a
/// display hint and never an input to the presence decision, because deleting an
/// EARLIER twin would otherwise mark a thread stale, and an edit elsewhere in
/// the file is not staleness.
///
/// Both sides are line-ending normalised. `comrak` counts a lone CR as a line
/// ending while `str::lines` is LF-only, so without this a CRLF file never
/// matches a block pinned from its own content.
pub(crate) fn find(text: &str, block: &str, ordinal: u32) -> Option<u32> {
    let text = normalize_endings(text);
    let block = normalize_endings(block);
    let lines: Vec<&str> = text.lines().collect();
    let starts = occurrences(&lines, &block);
    let index = (ordinal as usize).min(starts.len().checked_sub(1)?);

    u32::try_from(starts[index] + 1).ok()
}

/// The 0-based line indices every occurrence of `block` starts at.
fn occurrences(lines: &[&str], block: &str) -> Vec<usize> {
    let wanted: Vec<&str> = block.lines().collect();
    if wanted.is_empty() || lines.len() < wanted.len() {
        return Vec::new();
    }

    (0..=lines.len() - wanted.len())
        .filter(|&i| lines[i..i + wanted.len()] == wanted[..])
        .collect()
}

/// CRLF and lone CR both become LF, so a block pinned from one file's bytes
/// matches the same content read back whatever its line endings are.
fn normalize_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[cfg(test)]
mod tests;
