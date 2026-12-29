//! The deleted lines and the added ones are diffed as two whole texts, as
//! `git --word-diff`, delta and VS Code do, so an edit that reflows lines still
//! emphasizes only the words that changed.

mod alignment;
mod budget;
mod edit;
mod edited_line;
mod refinement;
mod shared_ends;
mod whitespace;

#[cfg(test)]
pub(crate) use budget::WORD_DIFF_BUDGET;
#[cfg(test)]
pub(crate) use budget::tests::fake_clock::FakeClock;
pub(crate) use budget::{WordDiffBudget, WordDiffDeadline};
pub(crate) use refinement::Replacement;
use std::ops::Range;

use serde::{Deserialize, Serialize};
use trunk_git::widen;
use ts_rs::TS;

#[derive(Debug, Clone)]
pub(crate) struct WordSpan {
    pub start: u32,
    pub end: u32,
}

impl WordSpan {
    pub(crate) fn bytes(&self) -> Range<usize> {
        widen::indexes(self.start..self.end)
    }
}

/// `Partner` holds the hunk-line index of the opposite side's line, `Alone` a line the
/// word diff decided has none, and `Unknown` a line no word diff ran over, which the
/// view pairs by position.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Default, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinePairing {
    Partner {
        line: u32,
    },
    Alone,
    #[default]
    Unknown,
}

const RUN_BYTES_MAX: usize = 100_000;
const LINE_BYTES_MAX: usize = 500;

pub(crate) struct HunkWordDiff {
    pub spans: Vec<Vec<WordSpan>>,
    pub pairing: Vec<LinePairing>,
}

impl HunkWordDiff {
    pub(crate) fn of_plain_lines(count: usize) -> Self {
        Self {
            spans: vec![Vec::new(); count],
            pairing: vec![LinePairing::Unknown; count],
        }
    }
}

pub(crate) fn between_sides(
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

pub(crate) fn worth_refining(lengths: impl Iterator<Item = usize>) -> bool {
    let mut bytes = 0;
    for length in lengths {
        bytes += length;
        if length > LINE_BYTES_MAX || bytes > RUN_BYTES_MAX {
            return false;
        }
    }

    true
}
