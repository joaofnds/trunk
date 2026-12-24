//! Word-level emphasis for lines that replaced others.
//!
//! The deleted lines and the added ones are diffed as two whole
//! texts (the way git --word-diff, delta, and VS Code do), so an edit that
//! reflows lines still emphasizes only the words that changed.

mod alignment;
mod deadline;
mod edit;
mod refinement;

pub(crate) use deadline::WORD_DIFF_BUDGET;
pub use deadline::WordDiffDeadline;
pub(crate) use refinement::Replacement;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Serialize, Clone, Default)]
pub struct WordSpan {
    pub start: u32,
    pub end: u32,
    pub emphasized: bool,
}

/// How the split view should seat a changed line relative to the other side, decided by
/// the run-level word diff.
///
/// `Partner` names the hunk-line index of the homologous opposite-side line; `Alone` is
/// a line the word diff decided has no counterpart; `Unknown` means no word diff ran
/// over the line's run. The verdict is per run: a run the word diff skipped is all
/// `Unknown` and the view pairs it positionally, as before the word diff existed.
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
    pub(crate) fn of_plain_lines(count: usize) -> Self {
        Self {
            spans: vec![Vec::new(); count],
            pairing: vec![LinePairing::Unknown; count],
        }
    }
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
