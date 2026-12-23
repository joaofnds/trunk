//! The one hunk of a patch, rewritten to hold only the selected lines.

use super::Direction;
use crate::error::TrunkError;
use std::collections::HashSet;

/// One hunk's rewritten lines, with the line counts its header must declare.
#[derive(Default)]
pub(super) struct HunkBody {
    lines: Vec<Vec<u8>>,
    old_count: u32,
    new_count: u32,
    run: ChangeRun,
    /// The text of an unterminated old last line this patch terminates. The working
    /// tree spells that line terminated as the first addition after it, and only
    /// there: a later addition of the same text is a line of its own.
    terminated: Option<Vec<u8>>,
}

impl HunkBody {
    /// Rewrite one hunk's lines, keeping only what the selection stages.
    ///
    /// Each line becomes an addition, a deletion, context, or nothing, per the origin
    /// and selection table on `partial_patch_text`.
    pub(super) fn rewrite(
        patch: &git2::Patch<'_>,
        hunk_idx: usize,
        selected: &HashSet<u32>,
        direction: Direction,
    ) -> Result<Self, TrunkError> {
        let lines = selectable_lines(patch, hunk_idx, selected, direction)?;
        let last_staged_addition = lines
            .iter()
            .rposition(|line| line.origin == '+' && line.is_selected);

        let mut body = Self::default();
        for (at, line) in lines.iter().enumerate() {
            let content = line.content;
            if direction == Direction::Apply {
                // An unterminated old last line stays last only if nothing is staged
                // after it. A staged addition below it needs its newline, which the
                // working tree spells as the same text, terminated, among the additions.
                if line.origin == '-'
                    && !line.is_selected
                    && !content.ends_with(b"\n")
                    && last_staged_addition > Some(at)
                {
                    body.terminate(content);
                    continue;
                }

                if line.origin == '+' && body.terminated.take().is_some_and(|copy| copy == content)
                {
                    continue;
                }
            }

            match (line.origin, line.is_selected) {
                ('+', true) => body.add(content),
                ('-', true) => body.delete(content),
                // Absent from the side the patch starts from, and stays so.
                ('+', false) => {}
                _ => body.keep(content),
            }
        }
        body.run.flush_into(&mut body.lines);

        Ok(body)
    }

    pub(super) const fn leaves_no_lines(&self) -> bool {
        self.new_count == 0
    }

    pub(super) fn text(&self, old_start: u32) -> Vec<u8> {
        let header = format!(
            "@@ -{old_start},{} +{},{} @@\n",
            self.old_count,
            self.lone_new_start(old_start),
            self.new_count
        );

        [header.into_bytes(), self.lines.concat()].concat()
    }

    /// Where this hunk starts on its new side when it is a patch's only hunk.
    ///
    /// libgit2 places each hunk at its new-side start in the file as patched so far
    /// and does not search for it (probed, git2 0.21). The hunk's own new start
    /// counts every line the file's other hunks add or remove above it, which a
    /// one-hunk patch does not carry, so it is derived from the old side instead:
    /// the same lines precede the hunk on both sides. A side with no lines names the
    /// line before the hunk rather than its first, as git writes it.
    const fn lone_new_start(&self, old_start: u32) -> u32 {
        let preceding = if self.old_count == 0 {
            old_start
        } else {
            old_start.saturating_sub(1)
        };
        if self.new_count == 0 {
            preceding
        } else {
            preceding + 1
        }
    }

    fn add(&mut self, content: &[u8]) {
        self.run.additions.push(patch_line(b'+', content));
        self.new_count += 1;
    }

    fn delete(&mut self, content: &[u8]) {
        self.run.deletions.push(patch_line(b'-', content));
        self.old_count += 1;
    }

    /// A line on both sides, as context.
    fn keep(&mut self, content: &[u8]) {
        self.run.flush_into(&mut self.lines);
        self.lines.push(patch_line(b' ', content));
        self.old_count += 1;
        self.new_count += 1;
    }

    /// Give the old side's unterminated last line its newline.
    fn terminate(&mut self, content: &[u8]) {
        let copy = [content, b"\n"].concat();
        self.delete(content);
        self.add(&copy);
        self.terminated = Some(copy);
    }
}

/// A line of the hunk as the patch's direction reads it.
struct SelectableLine<'a> {
    origin: char,
    content: &'a [u8],
    is_selected: bool,
}

/// The hunk's lines, without the markers of a missing final newline. Reverting swaps
/// the sides, so a line added reads as one to delete and a line deleted as one to
/// add.
fn selectable_lines<'a>(
    patch: &'a git2::Patch<'_>,
    hunk_idx: usize,
    selected: &HashSet<u32>,
    direction: Direction,
) -> Result<Vec<SelectableLine<'a>>, TrunkError> {
    let mut lines = Vec::new();
    for line_idx in 0..patch.num_lines_in_hunk(hunk_idx)? {
        let line = patch.line_in_hunk(hunk_idx, line_idx)?;
        if is_no_newline_marker(line.origin()) {
            continue;
        }

        lines.push(SelectableLine {
            origin: match (line.origin(), direction) {
                ('+', Direction::Revert) => '-',
                ('-', Direction::Revert) => '+',
                (origin, _) => origin,
            },
            content: line.content(),
            is_selected: u32::try_from(line_idx).is_ok_and(|line| selected.contains(&line)),
        });
    }

    Ok(lines)
}

/// Whether libgit2 gave this origin to a no-newline-at-end-of-file marker.
///
/// It marks one side or the other (probed, git2 0.21): '>' the old side, '<' the
/// new side, '=' both. Which side it names does not matter here, because the
/// marker follows the line it annotates either way.
const fn is_no_newline_marker(origin: char) -> bool {
    matches!(origin, '<' | '>' | '=')
}

/// The changed lines between two pieces of context, held apart by side.
///
/// Reversing a patch turns each add into a delete and each delete into an add,
/// which leaves them interleaved in libgit2's original order. git writes a run's
/// deletions before its additions, and libgit2's own parser only accepts an
/// end-of-file marker on the last line of a side's run, so a patch built in the
/// interleaved order is rejected outright (probed, git2 0.21).
#[derive(Default)]
struct ChangeRun {
    deletions: Vec<Vec<u8>>,
    additions: Vec<Vec<u8>>,
}

impl ChangeRun {
    fn flush_into(&mut self, lines: &mut Vec<Vec<u8>>) {
        lines.append(&mut self.deletions);
        lines.append(&mut self.additions);
    }
}

/// One line of a hunk's body, its byte content as the file holds it after `marker`.
///
/// A line libgit2 hands over without a newline is the file's last, and git spells
/// that as the marker on its own line straight after. The marker counts toward
/// neither side's line count.
fn patch_line(marker: u8, content: &[u8]) -> Vec<u8> {
    let mut line = vec![marker];
    line.extend_from_slice(content);
    if !content.ends_with(b"\n") {
        line.extend_from_slice(b"\n\\ No newline at end of file\n");
    }
    line
}
