use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use self::opening::Source;
use super::side_content::SideContent;
use super::word_diff::compute_word_spans_for_hunk;
use super::{DiffHunk, DiffLine, DiffOrigin, FileDiff};
use crate::syntax::{Extension, SyntaxToken};
use crate::word_spans::WordDiffBudget;
use crate::{parallel, syntax};

mod opening;

/// A side whose windows together would parse more lines than this skips syntax
/// highlighting. The bound is on lines parsed, not on how deep the deepest one sits. A
/// TypeScript or Rust side at the cap takes 70 to 210 ms on an M5 Pro.
pub(super) const MAX_SYNTAX_PARSE_LINES: u32 = 5_000;

/// The error rates that chose this size are in
/// `docs/architecture/diff-highlighting.md`.
const SYNTAX_LOOKBACK_LINES: u32 = 150;

/// Syntax tokens come from each side's real file content, never from the diff line
/// stream, which is not either file version's real content.
pub fn enrich_file_diffs(file_diffs: &mut [FileDiff], sides: &[SideContent]) {
    for (file, side) in file_diffs.iter_mut().zip(sides) {
        enrich(file, side, WordDiffBudget::for_a_file());
    }
}

fn enrich(file: &mut FileDiff, side: &SideContent, mut budget: WordDiffBudget<'_>) {
    let old = side.old.as_deref().map(String::from_utf8_lossy);
    let new = side.new.as_deref().map(String::from_utf8_lossy);
    let sources = Sources { old, new };
    let lines = sources.highlight(&file.hunks, Extension::of(&file.path));

    for hunk in &mut file.hunks {
        let word_diff = budget.spend(|deadline| compute_word_spans_for_hunk(&hunk.lines, deadline));
        for (i, line) in hunk.lines.iter_mut().enumerate() {
            line.pairing = word_diff.pairing[i];
            let words = &word_diff.spans[i];
            let tokens = sources
                .line_shown_by(line)
                .and_then(|shown| lines.get(&shown))
                .filter(|parsed| parsed.content == strip_diff_newline(&line.content))
                .map(|parsed| parsed.tokens.as_slice())
                .unwrap_or_default();

            if !tokens.is_empty() || !words.is_empty() {
                let len = u32::try_from(line.content.len()).unwrap_or(u32::MAX);
                line.spans = syntax::merge_spans(tokens, words, len);
                syntax::merged_spans_to_utf16(&mut line.spans, &line.content);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum SourceLine {
    Old(u32),
    New(u32),
}

struct ParsedLine<'a> {
    content: &'a str,
    tokens: Vec<SyntaxToken>,
}

struct Sources<'a> {
    old: Option<Cow<'a, str>>,
    new: Option<Cow<'a, str>>,
}

impl Sources<'_> {
    /// A Context line falls back to the old side only when the whole new side is
    /// unavailable. One line that disagrees with its side's content gets no tokens.
    fn line_shown_by(&self, line: &DiffLine) -> Option<SourceLine> {
        match line.origin {
            DiffOrigin::Add => line.new_lineno.map(SourceLine::New),
            DiffOrigin::Context if self.new.is_some() => line.new_lineno.map(SourceLine::New),
            DiffOrigin::Delete | DiffOrigin::Context => line.old_lineno.map(SourceLine::Old),
            DiffOrigin::NoNewline => None,
        }
    }

    fn highlight(
        &self,
        hunks: &[DiffHunk],
        ext: Extension<'_>,
    ) -> HashMap<SourceLine, ParsedLine<'_>> {
        let mut old_lines = BTreeSet::new();
        let mut new_lines = BTreeSet::new();
        for line in hunks.iter().flat_map(|hunk| &hunk.lines) {
            match self.line_shown_by(line) {
                Some(SourceLine::Old(number)) => old_lines.insert(number),
                Some(SourceLine::New(number)) => new_lines.insert(number),
                None => false,
            };
        }

        let mut windows = Vec::new();
        if let Some(text) = &self.old {
            windows.extend(windows_of(text, ext, &old_lines, SourceLine::Old));
        }
        if let Some(text) = &self.new {
            windows.extend(windows_of(text, ext, &new_lines, SourceLine::New));
        }

        parallel::map(&windows, |window| window.parse(ext))
            .into_iter()
            .flatten()
            .collect()
    }
}

struct Window<'text, 'needed> {
    openings: Vec<&'text str>,
    first: u32,
    lines: Vec<&'text str>,
    needed: &'needed BTreeSet<u32>,
    side: fn(u32) -> SourceLine,
}

fn windows_of<'text, 'needed>(
    text: &'text str,
    ext: Extension<'_>,
    needed: &'needed BTreeSet<u32>,
    side: fn(u32) -> SourceLine,
) -> Vec<Window<'text, 'needed>> {
    let ranges = parse_windows(needed);
    let parsed: u64 = ranges
        .iter()
        .map(|&(start, end)| u64::from(end - start) + 1)
        .sum();
    if parsed > u64::from(MAX_SYNTAX_PARSE_LINES) {
        return Vec::new();
    }

    let lines: Vec<_> = text.split('\n').collect();
    let line_at = |number: u32| (number as usize).min(lines.len());
    let last_start = ranges.last().map_or(0, |&(first, _)| line_at(first - 1));
    let source = Source::new(&lines, ext, last_start);
    ranges
        .into_iter()
        .map(|(first, last)| {
            let start = line_at(first - 1);

            Window {
                openings: source.openings_of(start),
                first,
                lines: lines[start..line_at(last)].to_vec(),
                needed,
                side,
            }
        })
        .collect()
}

impl<'text> Window<'text, '_> {
    /// Every line is parsed for the state it leaves the next one, and only the needed
    /// ones are kept.
    fn parse(&self, ext: Extension<'_>) -> Vec<(SourceLine, ParsedLine<'text>)> {
        let Some(mut highlighter) = ext.highlighter() else {
            return Vec::new();
        };
        for line in &self.openings {
            syntax::highlight_line_with(&mut highlighter, line);
        }

        let mut parsed = Vec::new();
        for (number, &content) in (self.first..).zip(&self.lines) {
            let tokens = syntax::highlight_line_with(&mut highlighter, content);
            if self.needed.contains(&number) {
                parsed.push(((self.side)(number), ParsedLine { content, tokens }));
            }
        }

        parsed
    }
}

fn parse_windows(needed: &BTreeSet<u32>) -> Vec<(u32, u32)> {
    let mut windows: Vec<(u32, u32)> = Vec::new();

    for &line in needed {
        let start = line.saturating_sub(SYNTAX_LOOKBACK_LINES).max(1);
        match windows.last_mut() {
            Some((_, end)) if start <= end.saturating_add(1) => *end = line,
            _ => windows.push((start, line)),
        }
    }

    windows
}

fn strip_diff_newline(content: &str) -> &str {
    content.strip_suffix('\n').unwrap_or(content)
}

#[cfg(test)]
mod tests;
