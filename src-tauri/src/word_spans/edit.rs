use super::alignment::align;
use super::budget::WordDiffDeadline;
use super::edited_line::EditedLine;
use similar::{ChangeTag, DiffOp, InlineChangeOptions, TextDiff};

/// Past this share of an edit's changed lines emphasized, the edit reads as a
/// rewrite: plain add/delete coloring says that better than near-total marks. One
/// verdict per edit, since judging lines one by one left the most-changed lines as
/// the only unmarked ones.
///
/// A fraction rather than a float so the comparison is exact integer arithmetic.
const COVERAGE_MAX: (usize, usize) = (7, 10);

pub(super) struct Edit<'a> {
    pub(super) old: Vec<EditedLine<'a>>,
    pub(super) new: Vec<EditedLine<'a>>,
}

impl<'a> Edit<'a> {
    /// `None` where no word can be told apart from a rewrite of the lines.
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

        let pairs = align(old, new, deadline);
        for &(one, other) in &pairs {
            edit.old[one].partner = Some(other);
            edit.new[other].partner = Some(one);
        }
        for &(one, other) in &pairs {
            let (old, new) = (&mut edit.old[one], &mut edit.new[other]);
            old.unmark_shared_ends(new);
            old.narrow_with(new);
        }

        // The run-level diff can carry unchanged words across a line break. The marks then
        // tell the words that moved from the ones that are new, so every line keeps its own.
        let words_stay_in_place = edit.each_pair_keeps_its_words();
        if words_stay_in_place {
            edit.set_aside_new_lines(&pairs);
        }
        if edit.reads_as_a_rewrite() {
            return None;
        }

        if words_stay_in_place {
            edit.unmark_unrelated_lines();
        }
        for line in edit.old.iter_mut().chain(&mut edit.new) {
            line.trim_marks();
        }
        for (one, other) in pairs {
            edit.old[one].mark_changed_whitespace(&mut edit.new[other]);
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

    /// Answers whether the diff told any from the unchanged ones, even one of whitespace.
    fn mark_words(
        &mut self,
        diff: &TextDiff<'_, '_, str>,
        op: &DiffOp,
        deadline: &WordDiffDeadline,
    ) -> bool {
        // Lines added beside an edited one lower the share of words both sides have, and a
        // dotted path is a single word, so that share cannot tell an edit from a rewrite.
        let mut options = InlineChangeOptions::new();
        options.semantic_cleanup(true).min_ratio(0.0);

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

    /// Punctuation does not count, since the `;` of one statement matches that of any other.
    fn each_pair_keeps_its_words(&self) -> bool {
        let keep_their_words = |lines: &[EditedLine<'_>], others: &[EditedLine<'_>]| {
            lines
                .iter()
                .all(|line| line.keeps_its_words(line.partner.map(|other| &others[other])))
        };

        keep_their_words(&self.old, &self.new) && keep_their_words(&self.new, &self.old)
    }

    fn reads_as_a_rewrite(&self) -> bool {
        let lines = || self.old.iter().chain(&self.new);
        let changed: usize = lines().map(EditedLine::compared_bytes).sum();
        let emphasized: usize = lines().map(EditedLine::marked_bytes).sum();
        let (most, of) = COVERAGE_MAX;

        changed > 0 && emphasized * of > changed * most
    }

    /// The line's own tint says all of it is new or gone.
    fn set_aside_new_lines(&mut self, pairs: &[(usize, usize)]) {
        let end = (self.old.len(), self.new.len());
        let mut start = (0, 0);
        for &(old_end, new_end) in pairs.iter().chain([&end]) {
            let old = &mut self.old[start.0..old_end];
            let new = &mut self.new[start.1..new_end];
            if old.is_empty() || new.is_empty() {
                old.iter_mut().chain(new).for_each(EditedLine::set_aside);
            }
            start = (old_end + 1, new_end + 1);
        }
    }

    /// A line with others opposite it keeps its marks where the two sides share some
    /// punctuation, since those tell which words were replaced.
    fn unmark_unrelated_lines(&mut self) {
        for line in self.old.iter_mut().chain(&mut self.new) {
            if line.partner.is_none() && line.keeps_nothing() {
                line.spans.clear();
            }
        }
    }
}
