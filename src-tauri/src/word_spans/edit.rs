//! The words one edit changed, and the rules that keep their marks readable.

use super::alignment::align;
use super::deadline::WordDiffDeadline;
use crate::word_spans::WordSpan;
use similar::{ChangeTag, DiffOp, InlineChangeOptions, TextDiff};

/// Past this share of an edit's changed lines emphasized, the edit reads as a
/// rewrite: plain add/delete coloring says that better than near-total marks. One
/// verdict per edit, since judging lines one by one left the most-changed lines as
/// the only unmarked ones.
///
/// A fraction rather than a float so the comparison is exact integer arithmetic.
const COVERAGE_MAX: (usize, usize) = (7, 10);
/// An unemphasized whitespace gap this short between two emphasized spans is
/// visual confetti; bridging it yields fewer, larger spans.
const GAP_BRIDGE_MAX: u32 = 2;

/// Neighbouring lines replaced by others, each with the words that changed.
pub(super) struct Edit<'a> {
    pub(super) old: Vec<EditedLine<'a>>,
    pub(super) new: Vec<EditedLine<'a>>,
}

pub(super) struct EditedLine<'a> {
    text: &'a str,
    pub(super) spans: Vec<WordSpan>,
    /// How much of the text the diff left unchanged.
    retained_bytes: usize,
    /// The line of the other side this one is a version of.
    pub(super) partner: Option<usize>,
}

impl<'a> Edit<'a> {
    /// The edit `op` stands for, or `None` where no word can be told apart from a
    /// rewrite of the lines.
    pub(super) fn read(
        diff: &TextDiff<'_, '_, str>,
        op: &DiffOp,
        old: &[&'a str],
        new: &[&'a str],
        deadline: &WordDiffDeadline,
    ) -> Option<Self> {
        let mut edit = Self::of_unmarked(old, new);
        if !edit.mark_words(diff, op, deadline) {
            return None;
        }

        for (one, other) in align(old, new, deadline) {
            edit.old[one].partner = Some(other);
            edit.new[other].partner = Some(one);
        }
        // The run-level diff can carry unchanged words across a line break. Narrow
        // marks only when every pair retains its own share of the text.
        let narrows = edit.each_pair_keeps_its_text();
        if narrows {
            edit.narrow_to_changed_members();
        }
        if edit.reads_as_a_rewrite() {
            return None;
        }

        if narrows {
            edit.clear_lines_alone();
        }

        Some(edit)
    }

    fn of_unmarked(old: &[&'a str], new: &[&'a str]) -> Self {
        let unmarked =
            |lines: &[&'a str]| lines.iter().copied().map(EditedLine::unmarked).collect();

        Self {
            old: unmarked(old),
            new: unmarked(new),
        }
    }

    /// Mark each changed word. Answers whether the diff told any from the unchanged
    /// ones, even one of whitespace, which gets no mark.
    fn mark_words(
        &mut self,
        diff: &TextDiff<'_, '_, str>,
        op: &DiffOp,
        deadline: &WordDiffDeadline,
    ) -> bool {
        let mut options = InlineChangeOptions::new();
        options.semantic_cleanup(true);
        if self.old.len() == 1 && self.new.len() == 1 {
            // A dotted path may be a single Unicode word. Judge the edit
            // after narrowing its members, even with no other tokens in common.
            options.min_ratio(0.0);
        }

        let mut found = false;
        for change in
            diff.iter_inline_changes_with_options_deadline(op, options, Some(deadline.instant()))
        {
            let line = match change.tag() {
                ChangeTag::Delete => change
                    .old_index()
                    .map(|line| &mut self.old[line - op.old_range().start]),
                ChangeTag::Insert => change
                    .new_index()
                    .map(|line| &mut self.new[line - op.new_range().start]),
                ChangeTag::Equal => None,
            };
            if let Some(line) = line {
                line.mark(change.values());
                found |= change
                    .values()
                    .iter()
                    .any(|(changed, segment)| *changed && !segment.is_empty());
            }
        }

        found
    }

    fn each_pair_keeps_its_text(&self) -> bool {
        let keeps_its_text = |line: &EditedLine<'_>, others: &[EditedLine<'_>]| {
            line.retained_bytes == line.partner.map_or(0, |other| others[other].retained_bytes)
        };

        self.old.iter().all(|line| keeps_its_text(line, &self.new))
            && self.new.iter().all(|line| keeps_its_text(line, &self.old))
    }

    fn narrow_to_changed_members(&mut self) {
        for old in &mut self.old {
            if let Some(new) = old.partner {
                old.narrow_with(&mut self.new[new]);
            }
        }
    }

    fn reads_as_a_rewrite(&self) -> bool {
        let mut changed = 0;
        let mut emphasized = 0;
        for line in self.lines() {
            changed += line.text.trim_end_matches(['\n', '\r']).len();
            emphasized += line
                .spans
                .iter()
                .map(|span| (span.end - span.start) as usize)
                .sum::<usize>();
        }
        let (most, of) = COVERAGE_MAX;

        // emphasized / changed > most / of, cross-multiplied so nothing rounds.
        changed > 0 && emphasized * of > changed * most
    }

    fn clear_lines_alone(&mut self) {
        for line in self.old.iter_mut().chain(&mut self.new) {
            if line.partner.is_none() {
                line.spans.clear();
            }
        }
    }

    fn lines(&self) -> impl Iterator<Item = &EditedLine<'a>> {
        self.old.iter().chain(&self.new)
    }
}

impl<'a> EditedLine<'a> {
    const fn unmarked(text: &'a str) -> Self {
        Self {
            text,
            spans: Vec::new(),
            retained_bytes: 0,
            partner: None,
        }
    }

    /// Mark the changed ones among `segments`, which cover the line in order.
    fn mark(&mut self, segments: &[(bool, &str)]) {
        let mut offset = 0;
        for (changed, segment) in segments {
            let end = offset + byte_count(segment);
            if *changed && end > offset {
                self.add_span(offset, end);
            } else {
                self.retained_bytes += segment.trim().len();
            }
            offset = end;
        }

        self.spans
            .retain(|span| !is_blank(self.text, span.start, span.end));
    }

    /// Add a span after the others, joined to the last one across a tiny gap of
    /// whitespace.
    fn add_span(&mut self, start: u32, end: u32) {
        if let Some(last) = self.spans.last_mut()
            && start - last.end <= GAP_BRIDGE_MAX
            && is_blank(self.text, last.end, start)
        {
            last.end = end;
            return;
        }

        self.spans.push(WordSpan {
            start,
            end,
            emphasized: true,
        });
    }

    /// Take the matching members of a dotted path out of the marks both lines have.
    ///
    /// Unicode word boundaries keep dotted paths together, so a changed member marks
    /// the whole path. The members that match keep the ordinary syntax color.
    fn narrow_with(&mut self, other: &mut Self) {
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
            let (before, after) = shared_members(
                &self.text[span.start as usize..end],
                &other.text[other_span.start as usize..other_end],
            );
            for span in [span, other_span] {
                span.start += before;
                span.end -= after;
            }
        }

        self.spans.retain(|span| span.start < span.end);
        other.spans.retain(|span| span.start < span.end);
    }
}

fn is_blank(text: &str, start: u32, end: u32) -> bool {
    text[start as usize..end as usize].trim().is_empty()
}

/// How many bytes of whole members, dots included, two dotted paths share at their
/// starts and at their ends.
fn shared_members(mut one: &str, mut other: &str) -> (u32, u32) {
    let (mut before, mut after) = (0, 0);
    while let (Some((first, rest)), Some((other_first, other_rest))) =
        (one.split_once('.'), other.split_once('.'))
        && first == other_first
    {
        before += byte_count(first) + 1;
        (one, other) = (rest, other_rest);
    }
    while let (Some((rest, last)), Some((other_rest, other_last))) =
        (one.rsplit_once('.'), other.rsplit_once('.'))
        && last == other_last
    {
        after += byte_count(last) + 1;
        (one, other) = (rest, other_rest);
    }

    (before, after)
}

fn byte_count(text: &str) -> u32 {
    u32::try_from(text.len()).expect("a refined line fits in 500 bytes")
}
