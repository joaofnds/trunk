use std::iter;
use std::ops::Range;
use std::str::Chars;

use serde::{Deserialize, Serialize};
use trunk_git::widen;
use ts_rs::TS;

use crate::syntax::SyntaxToken;
use crate::word_spans::WordSpan;

#[derive(Debug, Serialize, Deserialize, Clone, Default, PartialEq, Eq, TS)]
pub struct MergedSpan {
    pub start: u32,
    pub end: u32,
    pub syntax_class: String,
    pub emphasized: bool,
}

/// Both inputs must be in order and not overlap. The offsets are the ones the window
/// slices a string by.
#[must_use]
pub(crate) fn spans_of(line: &str, tokens: &[SyntaxToken], words: &[WordSpan]) -> Vec<MergedSpan> {
    let is_ascii = line.is_ascii();
    let mut offsets = Utf16Offsets::of(line);
    let mut offset_of = |byte| if is_ascii { byte } else { offsets.at(byte) };

    stretches(line, tokens, words)
        .map(|stretch| MergedSpan {
            start: offset_of(stretch.bytes.start),
            end: offset_of(stretch.bytes.end),
            syntax_class: stretch.class.to_owned(),
            emphasized: stretch.emphasized,
        })
        .collect()
}

pub(crate) struct ClassedText<'a> {
    pub(crate) text: &'a str,
    /// Empty where no token covers the text.
    pub(crate) class: &'static str,
    pub(crate) emphasized: bool,
}

pub(crate) fn classed_text<'a>(
    line: &'a str,
    tokens: &'a [SyntaxToken],
    words: &'a [WordSpan],
) -> impl Iterator<Item = ClassedText<'a>> {
    stretches(line, tokens, words).map(|stretch| ClassedText {
        text: &line[widen::indexes(stretch.bytes)],
        class: stretch.class,
        emphasized: stretch.emphasized,
    })
}

struct Stretch {
    bytes: Range<u32>,
    class: &'static str,
    emphasized: bool,
}

fn stretches<'a>(
    line: &str,
    tokens: &'a [SyntaxToken],
    words: &'a [WordSpan],
) -> impl Iterator<Item = Stretch> + use<'a> {
    let line_end = u32::try_from(line.len()).unwrap_or(u32::MAX);
    let mut tokens = tokens.iter().peekable();
    let mut words = words.iter().peekable();
    let mut start = 0;

    iter::from_fn(move || {
        if start >= line_end {
            return None;
        }

        while tokens.next_if(|token| token.end <= start).is_some() {}
        while words.next_if(|word| word.end <= start).is_some() {}
        let token = tokens.peek();
        let word = words.peek();

        let end = line_end
            .min(token.map_or(line_end, |token| {
                next_edge(&(token.start..token.end), start)
            }))
            .min(word.map_or(line_end, |word| next_edge(&(word.start..word.end), start)));

        let stretch = Stretch {
            bytes: start..end,
            class: token
                .filter(|token| token.start <= start)
                .map_or("", |token| token.scope),
            emphasized: word.is_some_and(|word| word.start <= start),
        };
        start = end;

        Some(stretch)
    })
}

const fn next_edge(range: &Range<u32>, position: u32) -> u32 {
    if range.start > position {
        range.start
    } else {
        range.end
    }
}

/// Only moves forward, so a byte before the last one asked for converts wrong.
struct Utf16Offsets<'a> {
    chars: Chars<'a>,
    byte: u32,
    utf16: u32,
}

impl<'a> Utf16Offsets<'a> {
    fn of(line: &'a str) -> Self {
        Self {
            chars: line.chars(),
            byte: 0,
            utf16: 0,
        }
    }

    fn at(&mut self, byte: u32) -> u32 {
        while self.byte < byte {
            let Some(character) = self.chars.next() else {
                break;
            };

            self.byte += units(character.len_utf8());
            self.utf16 += units(character.len_utf16());
        }

        self.utf16
    }
}

fn units(of_a_character: usize) -> u32 {
    u32::try_from(of_a_character).expect("a character takes four units at most")
}

#[cfg(test)]
mod tests;
