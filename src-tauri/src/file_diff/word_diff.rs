use std::borrow::Cow;
use std::ops::Range;

use super::DiffLine;
use crate::word_spans::{self, HunkWordDiff, LinePairing, Replacement, WordDiffDeadline};
use trunk_git::diff::Origin;

/// The diff that marks the words also decides the pairing. Positional pairing
/// emphasized nearly everything on reflowed prose and seated unrelated lines side by
/// side.
#[must_use]
pub(crate) fn compute_word_spans_for_hunk(
    lines: &[DiffLine],
    deadline: &WordDiffDeadline,
) -> HunkWordDiff {
    let mut result = HunkWordDiff::of_plain_lines(lines.len());
    let mut at = 0;

    while at < lines.len() {
        let deleted = run_of(Origin::Delete, lines, at);
        // The marker annotates the delete above it, so it sits between the two
        // runs of a replacement. Ending the run at it would strand both sides.
        let marker = lines
            .get(deleted.end)
            .filter(|line| !deleted.is_empty() && line.origin == Origin::NoNewline);
        let added = run_of(
            Origin::Add,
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

fn run_of(origin: Origin, lines: &[DiffLine], start: usize) -> Range<usize> {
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
    let lengths = lines[deleted.clone()]
        .iter()
        .chain(&lines[added.clone()])
        .map(|line| line.content.len());
    if deadline.is_past() || !word_spans::worth_refining(lengths) {
        return;
    }

    let (old_start, new_start) = (deleted.start, added.start);
    let (old, new) = (ended_alike(&lines[deleted]), ended_alike(&lines[added]));
    let replacement = Replacement {
        old_start,
        new_start,
        old: old.iter().map(AsRef::as_ref).collect(),
        new: new.iter().map(AsRef::as_ref).collect(),
    };

    replacement.refine(deadline, result);
}

/// A line whose break is all that changed is then equal to the one it replaced, and the
/// two are partners.
fn ended_alike(lines: &[DiffLine]) -> Vec<Cow<'_, str>> {
    lines
        .iter()
        .map(
            |DiffLine { content, .. }| match content.strip_suffix("\r\n") {
                Some(line) => Cow::Owned(format!("{line}\n")),
                None if content.ends_with('\n') => Cow::Borrowed(content.as_str()),
                None => Cow::Owned(format!("{content}\n")),
            },
        )
        .collect()
}

#[cfg(test)]
mod tests;
