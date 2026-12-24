use std::ops::Range;

use crate::syntax::SyntaxToken;
use crate::word_spans::WordSpan;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, Eq, TS)]
pub struct MergedSpan {
    pub start: u32,
    pub end: u32,
    pub syntax_class: String,
    pub emphasized: bool,
}

/// Merge syntax tokens and word spans into one array that covers bytes 0 to `content_len`
/// with no gaps. Both inputs are in order and do not overlap.
#[must_use]
pub(crate) fn merge_spans(
    syntax_tokens: &[SyntaxToken],
    word_spans: &[WordSpan],
    content_len: u32,
) -> Vec<MergedSpan> {
    let mut tokens = syntax_tokens.iter().peekable();
    let mut words = word_spans.iter().peekable();
    let mut merged = Vec::new();

    let mut start = 0;
    while start < content_len {
        while tokens.next_if(|token| token.end <= start).is_some() {}
        while words.next_if(|word| word.end <= start).is_some() {}
        let token = tokens.peek();
        let word = words.peek();

        let end = content_len
            .min(token.map_or(content_len, |token| {
                next_edge(&(token.start..token.end), start)
            }))
            .min(word.map_or(content_len, |word| {
                next_edge(&(word.start..word.end), start)
            }));

        merged.push(MergedSpan {
            start,
            end,
            syntax_class: token
                .filter(|token| token.start <= start)
                .map(|token| token.scope.to_owned())
                .unwrap_or_default(),
            emphasized: word.is_some_and(|word| word.start <= start && word.emphasized),
        });
        start = end;
    }

    merged
}

/// Where `range`, which is not over at `position`, next begins or ends after it.
const fn next_edge(range: &Range<u32>, position: u32) -> u32 {
    if range.start > position {
        range.start
    } else {
        range.end
    }
}

/// Re-express merged span offsets as UTF-16 code units, in place.
///
/// Rust-side span math is UTF-8 byte-based; the frontend renders with
/// `content.slice(start, end)`, which indexes UTF-16 code units, so spans convert here,
/// once, before they ship. Requires spans sorted and non-overlapping, as `merge_spans`
/// emits them: the walker only moves forward, so an offset behind a previously visited
/// one converts wrong.
pub(crate) fn merged_spans_to_utf16(spans: &mut [MergedSpan], content: &str) {
    if content.is_ascii() {
        return;
    }

    let mut chars = content.chars();
    let mut byte: u32 = 0;
    let mut utf16: u32 = 0;
    let mut advance_to = |target: u32| {
        while byte < target {
            let Some(c) = chars.next() else { break };
            // Both are at most 4, so neither conversion can fail.
            byte += u32::from(u8::try_from(c.len_utf8()).unwrap_or(4));
            utf16 += u32::from(u8::try_from(c.len_utf16()).unwrap_or(2));
        }
        utf16
    };

    for span in spans {
        span.start = advance_to(span.start);
        span.end = advance_to(span.end);
    }
}

#[cfg(test)]
mod tests;
