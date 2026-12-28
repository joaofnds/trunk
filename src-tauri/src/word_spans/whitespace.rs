use std::iter;
use std::ops::Range;

use super::shared_ends::SharedEnds;

pub(super) struct ChangedWhitespace {
    pub(super) old: Vec<Range<usize>>,
    pub(super) new: Vec<Range<usize>>,
}

impl ChangedWhitespace {
    /// `None` where the lines differ in more than whitespace.
    pub(super) fn between(old: &str, new: &str) -> Option<Self> {
        if characters(old).ne(characters(new)) {
            return None;
        }

        let mut changed = Self {
            old: Vec::new(),
            new: Vec::new(),
        };
        for (before, after) in blank_runs(old).zip(blank_runs(new)) {
            let ends = SharedEnds::of(&old[before.clone()], &new[after.clone()]);
            changed.old.extend(inside(before, &ends));
            changed.new.extend(inside(after, &ends));
        }

        Some(changed)
    }
}

fn characters(line: &str) -> impl Iterator<Item = char> {
    line.split_whitespace().flat_map(str::chars)
}

/// The whitespace before, between and after the visible characters, most of it empty.
fn blank_runs(line: &str) -> impl Iterator<Item = Range<usize>> {
    let visible = || {
        line.char_indices()
            .filter(|(_, character)| !character.is_whitespace())
    };
    let starts = visible().map(|(at, character)| at + character.len_utf8());
    let ends = visible().map(|(at, _)| at);

    iter::once(0)
        .chain(starts)
        .zip(ends.chain(iter::once(line.len())))
        .map(|(start, end)| start..end)
}

fn inside(run: Range<usize>, ends: &SharedEnds) -> Option<Range<usize>> {
    let changed = run.start + ends.before..run.end - ends.after;

    (!changed.is_empty()).then_some(changed)
}
