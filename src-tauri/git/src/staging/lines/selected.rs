use std::collections::HashSet;

use super::LineSelection;
use crate::diff::{Hunk, Origin};

/// The changed lines the user chose from one hunk.
///
/// They are laid over the text of a side of the file, and the lines left alone come from
/// that text. The hunk cannot supply them, since with whitespace ignored it spells a
/// line both sides hold the way the new side does.
pub(in crate::staging) struct SelectedLines {
    hunk: Hunk,
    chosen: HashSet<u32>,
}

impl SelectedLines {
    /// `None` when the selection holds no changed line.
    pub(in crate::staging) fn of(hunk: Hunk, selection: LineSelection<'_>) -> Option<Self> {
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
    pub(in crate::staging) fn are_the_whole_hunk(&self) -> bool {
        self.chosen.len() == self.hunk.changed_lines().len()
    }

    /// The old side's text with the chosen lines changed.
    #[must_use]
    pub(super) fn applied_to(&self, old: &[u8]) -> Vec<u8> {
        let side = HunkSide {
            start: self.hunk.old_start,
            held: self.hunk.old_lines,
            own: Origin::Delete,
        };

        self.laid_over(old, &side)
    }

    /// The new side's text with the chosen lines back as the old side has them.
    #[must_use]
    pub(in crate::staging) fn reverted_in(&self, new: &[u8]) -> Vec<u8> {
        let side = HunkSide {
            start: self.hunk.new_start,
            held: self.hunk.new_lines,
            own: Origin::Add,
        };

        self.laid_over(new, &side)
    }

    fn laid_over(&self, text: &[u8], side: &HunkSide) -> Vec<u8> {
        let mut lines = text.split_inclusive(|&byte| byte == b'\n');
        let mut laid = LaidLines::default();
        let mut open_end = None;
        laid.extend(lines.by_ref().take(side.lines_before()));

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
    start: u32,
    held: u32,
    own: Origin,
}

impl HunkSide {
    /// A hunk that holds none of the side's lines starts at the line before it.
    const fn lines_before(&self) -> usize {
        let before = if self.held == 0 {
            self.start
        } else {
            self.start.saturating_sub(1)
        };

        before as usize
    }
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

#[cfg(test)]
mod tests;
