//! Word-level emphasis for diff hunks.
//!
//! Each delete run and the add run that follows it are diffed as two whole
//! texts (the way git --word-diff, delta, and VS Code do), so an edit that
//! reflows lines still emphasizes only the words that changed.

mod alignment;
mod deadline;
mod edit;
mod refinement;

use crate::file_diff::{DiffLine, DiffOrigin, LinePairing};
pub(crate) use deadline::WORD_DIFF_BUDGET;
pub use deadline::WordDiffDeadline;
use refinement::Replacement;
use serde::Serialize;
use std::ops::Range;

#[derive(Debug, Serialize, Clone, Default)]
pub struct WordSpan {
    pub start: u32,
    pub end: u32,
    pub emphasized: bool,
}

/// A run's worth of old or new text may not be word-diffed past these bounds:
/// beyond them the content is a rewrite or generated text, where emphasis is
/// noise and the diff cost is unbounded.
const RUN_BYTES_MAX: usize = 100_000;
const LINE_BYTES_MAX: usize = 500;

/// What the run-level word diff learned about a hunk: the emphasized spans
/// per line, and how the split view should seat each line (`LinePairing`).
pub struct HunkWordDiff {
    pub spans: Vec<Vec<WordSpan>>,
    pub pairing: Vec<LinePairing>,
}

impl HunkWordDiff {
    fn of_plain_lines(count: usize) -> Self {
        Self {
            spans: vec![Vec::new(); count],
            pairing: vec![LinePairing::Unknown; count],
        }
    }
}

/// Word-diff all Delete/Add runs within a hunk, spending no refinement time past
/// `deadline`.
///
/// Both result Vecs are parallel to `lines`. The diff that marks the words also
/// decides the pairing. Positional per-line pairing emphasized nearly everything on
/// reflowed prose and seated unrelated lines side by side.
#[must_use]
pub fn compute_word_spans_for_hunk(
    lines: &[DiffLine],
    deadline: &WordDiffDeadline,
) -> HunkWordDiff {
    let mut result = HunkWordDiff::of_plain_lines(lines.len());
    let mut at = 0;

    while at < lines.len() {
        let deleted = run_of(DiffOrigin::Delete, lines, at);
        // The marker annotates the delete above it, so it sits between the two
        // runs of a replacement. Ending the run at it would strand both sides.
        let marker = lines
            .get(deleted.end)
            .filter(|line| !deleted.is_empty() && line.origin == DiffOrigin::NoNewline);
        let added = run_of(
            DiffOrigin::Add,
            lines,
            deleted.end + usize::from(marker.is_some()),
        );
        at = added.end.max(at + 1);

        if deleted.is_empty() || added.is_empty() {
            result.pairing[deleted].fill(LinePairing::Alone);
            result.pairing[added].fill(LinePairing::Alone);
        } else {
            emphasize(lines, deleted, added, deadline, &mut result);
        }
    }

    result
}

/// The lines of one origin that follow each other from `start` on.
fn run_of(origin: DiffOrigin, lines: &[DiffLine], start: usize) -> Range<usize> {
    let length = lines[start..]
        .iter()
        .take_while(|line| line.origin == origin)
        .count();

    start..start + length
}

fn emphasize(
    lines: &[DiffLine],
    deleted: Range<usize>,
    added: Range<usize>,
    deadline: &WordDiffDeadline,
    result: &mut HunkWordDiff,
) {
    let contents = |run: Range<usize>| -> Vec<&str> {
        lines[run]
            .iter()
            .map(|line| line.content.as_str())
            .collect()
    };
    let replacement = Replacement {
        old_start: deleted.start,
        new_start: added.start,
        old: contents(deleted),
        new: contents(added),
    };
    let lengths = replacement.lines().map(str::len);
    if deadline.is_past() || !worth_refining(lengths) {
        return;
    }

    replacement.refine(deadline, result);
}

/// Refine the two line sequences the merge editor actually displays, which carry no
/// line endings.
pub(crate) fn for_conflict(
    ours: &[String],
    theirs: &[String],
    deadline: &WordDiffDeadline,
) -> Option<HunkWordDiff> {
    let replacement = Replacement {
        old_start: 0,
        new_start: ours.len(),
        old: ours.iter().map(String::as_str).collect(),
        new: theirs.iter().map(String::as_str).collect(),
    };
    let lengths = replacement.lines().map(|line| line.len() + 1);
    if ours.is_empty() || theirs.is_empty() || deadline.is_past() || !worth_refining(lengths) {
        return None;
    }

    let mut result = HunkWordDiff::of_plain_lines(ours.len() + theirs.len());
    replacement.refine(deadline, &mut result);

    Some(result)
}

fn worth_refining(lengths: impl Iterator<Item = usize>) -> bool {
    let mut bytes = 0;
    for length in lengths {
        bytes += length;
        if length > LINE_BYTES_MAX || bytes > RUN_BYTES_MAX {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests;
