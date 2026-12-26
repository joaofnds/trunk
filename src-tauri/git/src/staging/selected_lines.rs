use std::collections::HashSet;
use std::ops::Range;

use crate::changed_run::ReportedLines;
use crate::diff::{Hunk, Origin};
use crate::error::{Code, TrunkError};
use crate::git_path::display_git_path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineSelection<'a> {
    WholeHunk,
    /// Zero-based indices in the hunk, counting context and no-newline markers.
    Lines(&'a [u32]),
}

/// The changed lines the user chose from one hunk.
///
/// They are laid over the text of a side of the file, and the lines left alone come from
/// that text. The hunk cannot supply them, since with whitespace ignored it spells a
/// line both sides hold the way the new side does.
pub(super) struct SelectedLines {
    hunk: Hunk,
    chosen: HashSet<u32>,
}

impl SelectedLines {
    /// `None` when the selection holds no changed line.
    pub(super) fn of(hunk: Hunk, selection: LineSelection<'_>) -> Option<Self> {
        let changed: HashSet<_> = hunk.changed_lines().into_iter().collect();
        let chosen = match selection {
            LineSelection::WholeHunk => changed,
            LineSelection::Lines(lines) => lines
                .iter()
                .copied()
                .filter(|line| changed.contains(line))
                .collect(),
        };

        (!chosen.is_empty()).then_some(Self { hunk, chosen })
    }

    #[must_use]
    pub(super) fn are_the_whole_hunk(&self) -> bool {
        self.chosen.len() == self.hunk.changed_lines().len()
    }

    /// The old side's text with the chosen lines changed.
    #[must_use]
    pub(super) fn applied_to(&self, old: &[u8]) -> Vec<u8> {
        let held = ReportedLines {
            start: self.hunk.old_start,
            count: self.hunk.old_lines,
        };
        let side = HunkSide {
            held: held.range(),
            own: Origin::Delete,
        };

        self.laid_over(old, &side)
    }

    /// The new side's text with the chosen lines back as the old side has them.
    #[must_use]
    pub(super) fn reverted_in(&self, new: &[u8]) -> Vec<u8> {
        let held = ReportedLines {
            start: self.hunk.new_start,
            count: self.hunk.new_lines,
        };
        let side = HunkSide {
            held: held.range(),
            own: Origin::Add,
        };

        self.laid_over(new, &side)
    }

    fn laid_over(&self, text: &[u8], side: &HunkSide) -> Vec<u8> {
        let mut lines = text.split_inclusive(|&byte| byte == b'\n');
        let mut laid = LaidLines::default();
        let mut open_end = None;
        laid.extend(lines.by_ref().take(side.held.start as usize - 1));

        for (at, shown) in (0..).zip(&self.hunk.lines) {
            match shown.origin {
                Origin::NoNewline => {}
                Origin::Context => laid.extend(lines.next()),
                origin => {
                    let held = origin == side.own;
                    if held {
                        lines.next();
                    }

                    let newline = newline_gained(open_end.take(), &shown.content);
                    if held == self.chosen.contains(&at) {
                        continue;
                    }

                    match newline {
                        Some(newline) => laid.text.extend_from_slice(newline),
                        None => laid.push(&shown.content),
                    }
                    open_end = Some(shown.content.as_slice()).filter(|line| is_open(line));
                }
            }
        }
        laid.extend(lines);

        laid.text
    }
}

/// Where the hunk sits in one side's text, and how it marks the changed lines that text
/// holds.
struct HunkSide {
    held: Range<u32>,
    own: Origin,
}

/// The new side spells a last line that gained a newline as a line of its own, the first
/// one after it. A later line of that text is another line.
fn newline_gained<'a>(open_end: Option<&[u8]>, line: &'a [u8]) -> Option<&'a [u8]> {
    line.strip_prefix(open_end?)
        .filter(|rest| matches!(*rest, b"\n" | b"\r\n"))
}

fn is_open(line: &[u8]) -> bool {
    !line.is_empty() && !line.ends_with(b"\n")
}

/// Lines in a row, where only the last may lack its newline.
#[derive(Default)]
struct LaidLines {
    text: Vec<u8>,
}

impl LaidLines {
    fn extend<'a>(&mut self, lines: impl IntoIterator<Item = &'a [u8]>) {
        for line in lines {
            self.push(line);
        }
    }

    fn push(&mut self, line: &[u8]) {
        if is_open(&self.text) {
            let newline = last_newline(&self.text)
                .or_else(|| last_newline(line))
                .unwrap_or(b"\n");
            self.text.extend_from_slice(newline);
        }

        self.text.extend_from_slice(line);
    }
}

fn last_newline(text: &[u8]) -> Option<&'static [u8]> {
    let end = text.iter().rposition(|&byte| byte == b'\n')?;

    Some(if text[..end].ends_with(b"\r") {
        b"\r\n"
    } else {
        b"\n"
    })
}

pub(super) fn stale_hunk(file_path: &[u8]) -> TrunkError {
    TrunkError::new(
        Code::StaleHunk,
        format!(
            "{} changed since its diff was shown",
            display_git_path(file_path).text
        ),
    )
}

#[cfg(test)]
mod tests;
