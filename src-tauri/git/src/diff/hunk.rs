use std::sync::Arc;

use crate::error::TrunkError;

/// Every hunk of one patch, with its lines.
///
/// # Errors
///
/// Returns the git error when a hunk or a line will not read.
pub fn hunks_of(patch: &git2::Patch<'_>) -> Result<Vec<Hunk>, TrunkError> {
    let delta = patch.delta();
    let old_file = PatchFile::of(&delta.old_file());
    let new_file = PatchFile::of(&delta.new_file());
    let mut hunks = Vec::with_capacity(patch.num_hunks());

    for hunk_index in 0..patch.num_hunks() {
        let (hunk, line_count) = patch.hunk(hunk_index)?;
        let mut read = Hunk {
            old_file: old_file.clone(),
            new_file: new_file.clone(),
            header: hunk.header().to_vec(),
            old_start: hunk.old_start(),
            old_lines: hunk.old_lines(),
            new_start: hunk.new_start(),
            new_lines: hunk.new_lines(),
            lines: Vec::with_capacity(line_count),
        };
        for line_index in 0..line_count {
            read.lines
                .push(Line::of(&patch.line_in_hunk(hunk_index, line_index)?));
        }
        hunks.push(read);
    }

    Ok(hunks)
}

/// Which side of a hunk a line is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Context,
    Add,
    Delete,
    /// Git's note that a side ends without a newline.
    NoNewline,
}

/// One line of a hunk as git holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub origin: Origin,
    /// The bytes git holds for the line, its newline included, which need not be UTF-8.
    pub content: Vec<u8>,
    pub old_lineno: Option<u32>,
    pub new_lineno: Option<u32>,
}

impl Line {
    /// The line libgit2 reports.
    ///
    /// EOFNL markers ('<', '>', '=') carry line numbers too (probed, git2 0.21),
    /// which name no line of either file, so they carry none here. They keep their
    /// seat in the hunk because staging addresses lines by their index in it, which
    /// is libgit2's own patch line index.
    #[must_use]
    pub(crate) fn of(line: &git2::DiffLine<'_>) -> Self {
        let raw_origin = line.origin();
        let origin = match raw_origin {
            '+' => Origin::Add,
            '-' => Origin::Delete,
            '<' | '>' | '=' => Origin::NoNewline,
            _ => Origin::Context,
        };
        let (old_lineno, new_lineno) = if matches!(raw_origin, '+' | '-' | ' ') {
            (line.old_lineno(), line.new_lineno())
        } else {
            (None, None)
        };

        Self {
            origin,
            content: line.content().to_vec(),
            old_lineno,
            new_lineno,
        }
    }
}

/// The path and mode a patch can create, move or remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchFile {
    pub path: Vec<u8>,
    pub mode: u32,
}

impl PatchFile {
    fn of(file: &git2::DiffFile<'_>) -> Option<Arc<Self>> {
        if !file.exists() {
            return None;
        }

        Some(Arc::new(Self {
            path: file.path_bytes()?.to_vec(),
            mode: file.mode().into(),
        }))
    }
}

/// One hunk of a file's patch, with its lines in libgit2's patch order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// A patch can move a file. The same lines under a new name are a different action.
    pub old_file: Option<Arc<PatchFile>>,
    pub new_file: Option<Arc<PatchFile>>,
    /// The `@@ -a,b +c,d @@` line as git writes it, with its newline.
    pub header: Vec<u8>,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<Line>,
}

impl Hunk {
    /// Whether this is the hunk a view showed as `shown`: the same lines, starting on the
    /// same line of the old side.
    ///
    /// The old side is the one an edit elsewhere usually leaves in place, since the
    /// working tree changes under an unstaged diff and the index under a staged one. An
    /// edit to the old side above the hunk moves its start, and the hunk then reads as
    /// another rather than a guess.
    #[must_use]
    pub fn is_shown_as(&self, shown: &Self) -> bool {
        self.old_start == shown.old_start
            && self.old_file == shown.old_file
            && self.new_file == shown.new_file
            && self.lines.len() == shown.lines.len()
            && self
                .lines
                .iter()
                .zip(&shown.lines)
                .all(|(line, shown)| line.origin == shown.origin && line.content == shown.content)
    }

    /// The index of every added or deleted line, which is the whole hunk to act on.
    #[must_use]
    pub(crate) fn changed_lines(&self) -> Vec<u32> {
        (0..)
            .zip(&self.lines)
            .filter(|(_, line)| matches!(line.origin, Origin::Add | Origin::Delete))
            .map(|(index, _)| index)
            .collect()
    }
}

#[cfg(test)]
mod tests;
