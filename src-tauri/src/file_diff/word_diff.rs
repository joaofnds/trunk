//! The word diff of a hunk, whose lines are a mix of runs that replaced each other and
//! lines that did not change.

use std::ops::Range;

use super::{DiffLine, DiffOrigin};
use crate::word_spans::{self, HunkWordDiff, LinePairing, Replacement, WordDiffDeadline};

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
    if deadline.is_past() || !word_spans::worth_refining(lengths) {
        return;
    }

    replacement.refine(deadline, result);
}

#[cfg(test)]
mod tests;
