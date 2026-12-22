use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};

use super::side_content::SideContent;
use crate::types::{DiffHunk, DiffLine, DiffOrigin, FileDiff, SyntaxToken};
use crate::word_spans::{compute_word_spans_for_hunk, word_diff_budget};
use crate::{parallel, syntax};

/// A side whose windows together would parse more lines than this skips syntax
/// highlighting entirely (word-diff emphasis still applies). The bound is on
/// lines parsed, not on how deep the deepest one sits: a narrow hunk anywhere in
/// a file costs its span plus the lookback, while an added file or a full-file
/// view needs every line and its window is the whole file. A TypeScript or Rust side
/// at the cap takes 70 to 210 ms on an M5 Pro.
pub(super) const MAX_SYNTAX_PARSE_LINES: u32 = 5_000;

/// How many lines above each needed line its parse window starts.
/// Parser state at a line is set by the nearest enclosing construct, not by
/// line 1, so a bounded window reproduces a full parse: measured against this
/// repo's own TypeScript and Rust, 0.059% of lines differ at this size.
const SYNTAX_LOOKBACK_LINES: u32 = 250;

/// Enrich file diffs with word-level diff spans and syntax highlighting.
///
/// Syntax tokens come from each side's real file content (`sides`, parallel to
/// `file_diffs`), parsed by its own highlighter — never from the diff line
/// stream, which is not either file version's real content.
pub fn enrich_file_diffs(file_diffs: &mut [FileDiff], sides: &[SideContent]) {
    for (file, side) in file_diffs.iter_mut().zip(sides) {
        enrich(file, side);
    }
}

fn enrich(file: &mut FileDiff, side: &SideContent) {
    let old = side.old.as_deref().map(String::from_utf8_lossy);
    let new = side.new.as_deref().map(String::from_utf8_lossy);
    let sources = Sources { old, new };
    let lines = sources.highlight(&file.hunks, syntax::extension_from_path(&file.path));

    let word_diff_deadline = word_diff_budget();
    for hunk in &mut file.hunks {
        let word_diff = compute_word_spans_for_hunk(&hunk.lines, word_diff_deadline);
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

/// A line of one side's file, numbered from one.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum SourceLine {
    Old(u32),
    New(u32),
}

/// One line of a side's real file content, with the syntax tokens computed for
/// it by a highlighter fed every preceding line of its parse window.
struct ParsedLine<'a> {
    content: &'a str,
    tokens: Vec<SyntaxToken>,
}

/// Both sides' file content, as far as it could be read.
struct Sources<'a> {
    old: Option<Cow<'a, str>>,
    new: Option<Cow<'a, str>>,
}

impl Sources<'_> {
    /// The line a `DiffLine` takes its syntax tokens from: its own side by
    /// origin, except a Context line falls back to the old side when the new
    /// side's content is entirely unavailable. The fallback is for the whole side:
    /// one line that disagrees with its side's content gets no tokens.
    ///
    /// Both the choice of lines to parse and the token lookup answer from this one
    /// rule, so a side is never parsed up to a line nothing will read.
    fn line_shown_by(&self, line: &DiffLine) -> Option<SourceLine> {
        match line.origin {
            DiffOrigin::Add => line.new_lineno.map(SourceLine::New),
            DiffOrigin::Context if self.new.is_some() => line.new_lineno.map(SourceLine::New),
            DiffOrigin::Delete | DiffOrigin::Context => line.old_lineno.map(SourceLine::Old),
            DiffOrigin::NoNewline => None,
        }
    }

    /// The tokens of every line `hunks` show. The windows start from nothing they share, so
    /// they are parsed at the same time.
    fn highlight(&self, hunks: &[DiffHunk], ext: &str) -> HashMap<SourceLine, ParsedLine<'_>> {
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

/// A run of one side's lines, parsed by a highlighter of its own that has read `opening`
/// first.
struct Window<'text, 'needed> {
    opening: Vec<&'text str>,
    first: u32,
    lines: Vec<&'text str>,
    needed: &'needed BTreeSet<u32>,
    side: fn(u32) -> SourceLine,
}

/// The windows of `text` that colour the `needed` lines, or none when they would parse too
/// much.
fn windows_of<'text, 'needed>(
    text: &'text str,
    ext: &str,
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
    ranges
        .into_iter()
        .map(|(first, last)| {
            let (above, rest) = lines.split_at(line_at(first - 1));

            Window {
                opening: opening_tag(above, ext),
                first,
                lines: rest[..line_at(last) - above.len()].to_vec(),
                needed,
                side,
            }
        })
        .collect()
}

/// Files that begin as markup and hold another language only after the tag that opens it.
const MARKUP_FIRST: [&str; 7] = ["astro", "htm", "html", "php", "svelte", "vue", "xhtml"];

/// The tag that opened the language the lines after `above` are in, or nothing when they are
/// markup or `ext` never embeds another language. Without it, a window far below the tag
/// would read a script as markup.
fn opening_tag<'text>(above: &[&'text str], ext: &str) -> Vec<&'text str> {
    if !MARKUP_FIRST.contains(&ext) {
        return Vec::new();
    }

    let starts_with_any = |line: &str, tags: &[&str]| {
        let line = line.trim_start();
        tags.iter().any(|tag| line.starts_with(tag))
    };
    let last_tag = above.iter().rposition(|line| {
        starts_with_any(
            line,
            &["<script", "<style", "<?php", "</script", "</style", "?>"],
        )
    });
    let Some(start) = last_tag else {
        return Vec::new();
    };
    if starts_with_any(above[start], &["</", "?>"]) {
        return Vec::new();
    }

    let closes_tag = |line: &&str| line.contains('>') || line.starts_with("<?php");
    let length = above[start..]
        .iter()
        .position(closes_tag)
        .map_or(1, |at| at + 1);
    above[start..start + length].to_vec()
}

impl<'text> Window<'text, '_> {
    /// Every line is parsed for the state it leaves the next one, and only the needed ones
    /// are kept.
    fn parse(&self, ext: &str) -> Vec<(SourceLine, ParsedLine<'text>)> {
        let Some(mut highlighter) = syntax::create_highlighter(ext) else {
            return Vec::new();
        };
        for line in &self.opening {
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

/// The line ranges a side parses: each needed line opens a window
/// `SYNTAX_LOOKBACK_LINES` above itself, and windows that touch or overlap merge
/// into one, so the lines between distant hunks are never parsed.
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

/// The diff line's content with its one trailing `\n` stripped, so it can be
/// compared against a side line's content (never newline-terminated).
fn strip_diff_newline(content: &str) -> &str {
    content.strip_suffix('\n').unwrap_or(content)
}

#[cfg(test)]
mod tests;
