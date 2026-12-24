//! A replacement narrowed down to the words that changed.

use super::deadline::WordDiffDeadline;
use super::edit::{Edit, EditedLine};
use super::{HunkWordDiff, LinePairing};
use similar::{DiffOp, DiffTag, TextDiff};

/// A run of deleted lines and the run of added lines that replaced it.
pub(crate) struct Replacement<'a> {
    pub(crate) old: Vec<&'a str>,
    pub(crate) new: Vec<&'a str>,
    /// Where each run's first line is among the hunk's.
    pub(crate) old_start: usize,
    pub(crate) new_start: usize,
}

impl<'a> Replacement<'a> {
    pub(crate) fn lines(&self) -> impl Iterator<Item = &'a str> {
        self.old.iter().chain(&self.new).copied()
    }

    /// Write into `result` the emphasis and the pairing of each of the lines.
    pub(crate) fn refine(&self, deadline: &WordDiffDeadline, result: &mut HunkWordDiff) {
        let diff = similar::TextDiffConfig::default()
            .deadline(deadline.instant())
            .diff_slices(&self.old, &self.new);
        for op in diff.ops() {
            if deadline.is_past() {
                break;
            }

            self.refine_op(&diff, op, deadline, result);
        }

        // A deadline-cut verdict depends on machine timing. Use positional rows.
        if deadline.is_past() {
            result.pairing[self.old_start..][..self.old.len()].fill(LinePairing::Unknown);
            result.pairing[self.new_start..][..self.new.len()].fill(LinePairing::Unknown);
        }
    }

    fn refine_op(
        &self,
        diff: &TextDiff<'_, '_, str>,
        op: &DiffOp,
        deadline: &WordDiffDeadline,
        result: &mut HunkWordDiff,
    ) {
        let (old, new) = (op.old_range(), op.new_range());
        let (old_start, new_start) = (self.old_start + old.start, self.new_start + new.start);
        if op.tag() == DiffTag::Equal {
            for (old, new) in (old_start..).zip(new_start..).take(old.len()) {
                result.pairing[old] = partner(new);
                result.pairing[new] = partner(old);
            }
            return;
        }

        result.pairing[old_start..][..old.len()].fill(LinePairing::Alone);
        result.pairing[new_start..][..new.len()].fill(LinePairing::Alone);
        if let Some(edit) = Edit::read(diff, op, &self.old[old], &self.new[new], deadline) {
            result.record(old_start, edit.old, new_start);
            result.record(new_start, edit.new, old_start);
        }
    }
}

impl HunkWordDiff {
    fn record(&mut self, start: usize, edited: Vec<EditedLine<'_>>, partners_start: usize) {
        for (at, line) in (start..).zip(edited) {
            self.spans[at] = line.spans;
            if let Some(other) = line.partner {
                self.pairing[at] = partner(partners_start + other);
            }
        }
    }
}

fn partner(line: usize) -> LinePairing {
    LinePairing::Partner {
        line: u32::try_from(line).unwrap_or(u32::MAX),
    }
}
