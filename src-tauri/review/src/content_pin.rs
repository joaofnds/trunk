use serde::{Deserialize, Serialize};
use trunk_git::error::{Code, TrunkError};
use trunk_git::line_span::LineSpan;
use trunk_git::widen;
use trunk_git::working_tree_file::{
    WorkingTreeFile, read_tracked_working_tree_file, read_working_tree_file_without_links,
};
use ts_rs::TS;

use crate::comment_lines::CommentLines;

/// No commit oid: a comment on a current file writes nothing into the repository, so it
/// must find its lines by searching the file.
///
/// `ordinal` only decides which occurrence to render against, since keying staleness on
/// it would mark a thread stale when an earlier twin is deleted.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct ContentPin {
    pub file_path: String,
    pub block: String,
    pub ordinal: u32,
    #[serde(flatten)]
    pub span: CommentLines,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    WholeFile,
    Lines(LineSpan),
}

pub(crate) fn of_tracked_file(
    repo: &git2::Repository,
    file_path: &str,
    selection: Selection,
) -> Result<ContentPin, TrunkError> {
    let not_text = || TrunkError::new(Code::NotFound, format!("{file_path} is not text"));
    let bytes = match read_tracked_working_tree_file(repo, &file_path.into())? {
        WorkingTreeFile::Binary { .. } => return Err(not_text()),
        WorkingTreeFile::Text(bytes) => bytes,
    };

    let Ok(text) = String::from_utf8(bytes) else {
        return Err(not_text());
    };

    let file = TextFile {
        path: file_path,
        text: &text,
    };

    match selection {
        Selection::WholeFile => file.pin(),
        Selection::Lines(run) => file.pin_lines(run),
    }
}

/// None when a link stands anywhere on the path, since that path is stored text.
pub(crate) fn text_of(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<Option<String>, TrunkError> {
    match read_working_tree_file_without_links(repo, &file_path.into()) {
        Ok(WorkingTreeFile::Text(bytes)) => Ok(String::from_utf8(bytes).ok()),
        Err(unreadable) if unreadable.code == Code::IoError => Err(unreadable),
        Ok(WorkingTreeFile::Binary { .. }) | Err(_) => Ok(None),
    }
}

struct TextFile<'a> {
    path: &'a str,
    text: &'a str,
}

impl TextFile<'_> {
    /// The block is the file byte for byte, so the comment goes stale on any edit, a final
    /// newline or a line ending included.
    fn pin(&self) -> Result<ContentPin, TrunkError> {
        let lines = normalize_endings(self.text).lines().count();
        let last = u32::try_from(lines).unwrap_or(u32::MAX).max(1);

        Ok(ContentPin {
            file_path: self.path.to_owned(),
            block: self.text.to_owned(),
            ordinal: 0,
            span: LineSpan::try_from(1..=last)?.into(),
        })
    }

    fn pin_lines(&self, run: LineSpan) -> Result<ContentPin, TrunkError> {
        let normalized = normalize_endings(self.text);
        let lines: Vec<&str> = normalized.lines().collect();
        let (first, last) = (run.first(), run.last());
        let start = widen::index(first) - 1;
        let Some(selected) = lines.get(start..widen::index(last)) else {
            return Err(TrunkError::new(
                Code::InvalidRange,
                format!("{} has no lines {first}..{last}", self.path),
            ));
        };

        let block = selected.join("\n");
        // A selection of nothing but blank lines has no content to find, so the thread
        // would read stale from the moment it was written, and no edit could ever clear it.
        if block.trim().is_empty() {
            return Err(TrunkError::new(
                Code::InvalidRange,
                format!("{} lines {first}..{last} hold nothing to pin", self.path),
            ));
        }

        let ordinal = occurrences(&lines, &block)
            .iter()
            .position(|&found| found == start)
            .and_then(|i| u32::try_from(i).ok())
            .unwrap_or(0);

        Ok(ContentPin {
            file_path: self.path.to_owned(),
            block,
            ordinal,
            span: run.into(),
        })
    }
}

impl ContentPin {
    /// `None` is the whole staleness rule for a current-file thread. An occurrence
    /// surviving anywhere keeps it fresh, since the comment still shows against text it
    /// truthfully describes. Fewer occurrences than the ordinal renders at the last one.
    pub(crate) fn line_in(&self, text: &str) -> Option<u32> {
        let text = normalize_endings(text);
        let block = normalize_endings(&self.block);
        let lines: Vec<&str> = text.lines().collect();
        let starts = occurrences(&lines, &block);
        let index = widen::index(self.ordinal).min(starts.len().checked_sub(1)?);

        u32::try_from(starts[index] + 1).ok()
    }
}

fn occurrences(lines: &[&str], block: &str) -> Vec<usize> {
    let wanted: Vec<&str> = block.lines().collect();
    if wanted.is_empty() || lines.len() < wanted.len() {
        return Vec::new();
    }

    (0..=lines.len() - wanted.len())
        .filter(|&i| lines[i..i + wanted.len()] == wanted[..])
        .collect()
}

fn normalize_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[cfg(test)]
mod tests;
