use std::ops::Range;

use crate::syntax::merged_spans::spans_of;
use crate::word_spans::WordSpan;

pub(super) fn offsets(line: &str, word: Range<u32>) -> Vec<(u32, u32)> {
    let words = [WordSpan {
        start: word.start,
        end: word.end,
    }];

    spans_of(line, &[], &words)
        .iter()
        .map(|span| (span.start, span.end))
        .collect()
}
