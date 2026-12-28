use super::WordSpan;
use super::shared_ends::SharedEnds;
use super::whitespace::ChangedWhitespace;
use std::ops::Range;

const GAP_BRIDGE_MAX: u32 = 2;

pub(super) struct EditedLine<'a> {
    text: &'a str,
    pub(super) spans: Vec<WordSpan>,
    pub(super) partner: Option<usize>,
    compared: bool,
    retained: Retained,
}

/// The bytes of a line the diff found on the other side too.
#[derive(Default)]
struct Retained {
    all: usize,
    in_words: usize,
}

impl<'a> EditedLine<'a> {
    pub(super) fn unmarked(text: &'a str) -> Self {
        Self {
            text,
            spans: Vec::new(),
            partner: None,
            compared: true,
            retained: Retained::default(),
        }
    }

    pub(super) fn mark(&mut self, segments: &[(bool, &str)]) {
        let mut offset = 0;
        for (changed, segment) in segments {
            let end = offset + byte_count(segment);
            if *changed && end > offset {
                self.add_span(offset, end);
            } else {
                self.retained.all += segment.trim().len();
                self.retained.in_words += word_bytes(segment);
            }
            offset = end;
        }

        self.drop_empty_marks();
    }

    fn add_span(&mut self, start: u32, end: u32) {
        if let Some(last) = self.spans.last_mut()
            && start - last.end <= GAP_BRIDGE_MAX
            && is_blank(self.text, last.end, start)
        {
            last.end = end;
            return;
        }

        self.spans.push(WordSpan { start, end });
    }

    /// Whether it keeps as many letters of its words as `partner` does, which it does not
    /// where the diff carried a word to another line.
    pub(super) fn keeps_its_words(&self, partner: Option<&Self>) -> bool {
        self.retained.in_words == partner.map_or(0, |line| line.retained.in_words)
    }

    pub(super) const fn keeps_nothing(&self) -> bool {
        self.retained.all == 0
    }

    /// Takes it out of what the edit is judged by, since it has no line to be compared with.
    pub(super) fn set_aside(&mut self) {
        self.spans.clear();
        self.compared = false;
    }

    pub(super) fn compared_bytes(&self) -> usize {
        if self.compared {
            self.text.trim_end_matches(['\n', '\r']).len()
        } else {
            0
        }
    }

    pub(super) fn marked_bytes(&self) -> usize {
        self.spans
            .iter()
            .map(|span| (span.end - span.start) as usize)
            .sum()
    }

    /// Takes the marks off what both lines start and end with.
    pub(super) fn unmark_shared_ends(&mut self, other: &mut Self) {
        let ends = SharedEnds::of(self.text.trim(), other.text.trim());

        self.keep_marks_between(&ends);
        other.keep_marks_between(&ends);
    }

    fn keep_marks_between(&mut self, ends: &SharedEnds) {
        let indent = self.text.len() - self.text.trim_start().len();
        let first = byte_len(indent + ends.before);
        let last = byte_len(self.text.trim_end().len() - ends.after);

        self.spans.retain_mut(|span| {
            span.start = span.start.max(first);
            span.end = span.end.min(last);

            span.start < span.end
        });
    }

    /// Unicode word boundaries keep dotted paths together, so a changed member marks the
    /// whole path. What both paths share keeps the ordinary syntax color.
    pub(super) fn narrow_with(&mut self, other: &mut Self) {
        if self.spans.len() != other.spans.len() {
            return;
        }

        let (mut end, mut other_end) = (0, 0);
        for (span, other_span) in self.spans.iter_mut().zip(&mut other.spans) {
            let between = &self.text[end..span.start as usize];
            if between != &other.text[other_end..other_span.start as usize] {
                break;
            }

            (end, other_end) = (span.end as usize, other_span.end as usize);
            let shared = SharedEnds::of(
                &self.text[span.start as usize..end],
                &other.text[other_span.start as usize..other_end],
            );
            for span in [span, other_span] {
                span.start += byte_len(shared.before);
                span.end -= byte_len(shared.after);
            }
        }

        self.drop_empty_marks();
        other.drop_empty_marks();
    }

    fn drop_empty_marks(&mut self) {
        self.spans
            .retain(|span| !is_blank(self.text, span.start, span.end));
    }

    /// A mark over an indent, or over the space beside a word, reads as a change of its own.
    pub(super) fn trim_marks(&mut self) {
        let text = self.text;
        self.spans.retain_mut(|span| {
            let marked = &text[span.start as usize..span.end as usize];
            let from_its_text = marked.trim_start();
            span.start += byte_count(marked) - byte_count(from_its_text);
            span.end = span.start + byte_count(from_its_text.trim_end());

            span.start < span.end
        });
    }

    /// Two lines that differ in nothing else would look the same without it.
    pub(super) fn mark_changed_whitespace(&mut self, other: &mut Self) {
        if let Some(changed) = ChangedWhitespace::between(self.text, other.text) {
            self.spans = changed.old.into_iter().map(span_over).collect();
            other.spans = changed.new.into_iter().map(span_over).collect();
        }
    }
}

fn span_over(bytes: Range<usize>) -> WordSpan {
    WordSpan {
        start: byte_len(bytes.start),
        end: byte_len(bytes.end),
    }
}

fn is_blank(text: &str, start: u32, end: u32) -> bool {
    text[start as usize..end as usize].trim().is_empty()
}

fn word_bytes(text: &str) -> usize {
    text.split(|letter: char| !letter.is_alphanumeric())
        .map(str::len)
        .sum()
}

fn byte_count(text: &str) -> u32 {
    byte_len(text.len())
}

fn byte_len(bytes: usize) -> u32 {
    u32::try_from(bytes).expect("a refined line fits in 500 bytes")
}
