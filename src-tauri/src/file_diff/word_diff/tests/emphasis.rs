use crate::file_diff::DiffLine;
use crate::file_diff::word_diff::compute_word_spans_for_hunk;
use crate::word_spans::{FakeClock, HunkWordDiff, WordDiffBudget, WordSpan};

pub(super) fn word_diff(lines: &[DiffLine]) -> HunkWordDiff {
    let clock = FakeClock::stopped();
    let now = || clock.now();

    WordDiffBudget::timed_by(&now).spend(|deadline| compute_word_spans_for_hunk(lines, deadline))
}

pub(super) fn emphasized(line: &DiffLine, spans: &[WordSpan]) -> Vec<String> {
    spans
        .iter()
        .map(|s| line.content[s.start as usize..s.end as usize].to_string())
        .collect()
}

pub(super) fn all_emphasized(lines: &[DiffLine], spans: &[Vec<WordSpan>]) -> Vec<Vec<String>> {
    lines
        .iter()
        .zip(spans.iter())
        .map(|(l, s)| emphasized(l, s))
        .collect()
}
