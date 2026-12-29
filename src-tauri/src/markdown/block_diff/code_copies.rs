//! Code is compared line by line, as the source view compares a file, since its line
//! breaks are part of what it says.

use std::ops::Range;

use super::super::code::Code;
use super::super::mark::Mark;
use super::View;
use super::code_lines::{CodeLine, CodeSide, folded, whole};
use super::copies::Copies;
use super::lines::{LineDiff, Sides};
use crate::word_spans::{
    HunkWordDiff, Replacement, WordDiffBudget, WordDiffDeadline, worth_refining,
};

/// `None` when no line changed, as when only the language named above the code did.
pub(super) fn code_copies(
    before: &Code,
    after: &Code,
    view: &View<'_>,
    budget: &mut WordDiffBudget<'_>,
) -> Option<Copies> {
    let diff = if view.ignore_whitespace {
        LineDiff::ignoring_whitespace(&before.text, &after.text)
    } else {
        LineDiff::new(&before.text, &after.text)
    };
    let changes: Vec<Sides<Range<usize>>> = diff.changes().collect();
    if changes.is_empty() {
        return None;
    }

    let words = budget.spend(|deadline| changed_words(before, after, &changes, deadline));
    let (old_words, new_words) = words.spans.split_at(before.text.lines().count());
    let old = CodeSide {
        code: before,
        words: old_words,
        changes: changes.iter().map(|change| &change.before).collect(),
        mark: Mark::Removed,
    }
    .lines(view.window.context_lines);
    let new = CodeSide {
        code: after,
        words: new_words,
        changes: changes.iter().map(|change| &change.after).collect(),
        mark: Mark::Added,
    }
    .lines(view.window.context_lines);
    let merged = merged(&old, &new, &changes);

    Some(Copies {
        before: whole(&old),
        after: whole(&new),
        merged: Some(whole(&merged)),
        hunk_merged: folded(&merged),
        hunk_before: folded(&old),
        hunk_after: folded(&new),
    })
}

/// The before side's lines first, then the after side's.
fn changed_words(
    before: &Code,
    after: &Code,
    changes: &[Sides<Range<usize>>],
    deadline: &WordDiffDeadline<'_>,
) -> HunkWordDiff {
    let old: Vec<&str> = before.text.lines().collect();
    let new: Vec<&str> = after.text.lines().collect();
    let mut words = HunkWordDiff::of_plain_lines(old.len() + new.len());

    for change in changes {
        let replacement = Replacement {
            old_start: change.before.start,
            new_start: old.len() + change.after.start,
            old: old[change.before.clone()].to_vec(),
            new: new[change.after.clone()].to_vec(),
        };
        let replaces = !replacement.old.is_empty() && !replacement.new.is_empty();
        if replaces && worth_refining(replacement.lines().map(str::len)) && !deadline.is_past() {
            replacement.refine(deadline, &mut words);
        }
    }

    words
}

/// The after side's lines, with the ones it lost above the ones that took their place.
fn merged(old: &[CodeLine], new: &[CodeLine], changes: &[Sides<Range<usize>>]) -> Vec<CodeLine> {
    let mut merged = Vec::with_capacity(old.len() + new.len());
    let mut copied = 0;
    for change in changes {
        merged.extend_from_slice(&new[copied..change.after.start]);
        merged.extend_from_slice(&old[change.before.clone()]);
        copied = change.after.start;
    }
    merged.extend_from_slice(&new[copied..]);

    merged
}
