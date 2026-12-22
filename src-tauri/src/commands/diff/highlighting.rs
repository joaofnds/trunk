use std::collections::HashMap;

use super::side_content::SideContent;
use crate::syntax;
use crate::types::{DiffHunk, DiffLine, DiffOrigin, FileDiff, SyntaxToken};
use crate::word_spans::compute_word_spans_for_hunk;

/// A side whose windows together would parse more lines than this skips syntax
/// highlighting entirely (word-diff emphasis still applies). The bound is on
/// lines parsed, not on how deep the deepest one sits: a narrow hunk anywhere in
/// a file costs its span plus the lookback, while an added file or a full-file
/// view needs every line and its window is the whole file. Release-mode
/// measurements of a 2 399-line Rust file: 32–44 ms on a quiet
/// machine across six runs in two sessions (~60–75k lines/s), 173–196 ms on a
/// loaded machine during one gate-review run (~14k lines/s). At this cap:
/// ~85 ms/side quiet, ~360 ms/side loaded, per render, off the UI thread.
pub(super) const MAX_SYNTAX_PARSE_LINES: u32 = 5_000;

/// One line of a side's real file content, with the syntax tokens computed for
/// it by a highlighter fed every preceding line of its parse window.
struct SideLine<'a> {
    content: &'a str,
    tokens: Vec<SyntaxToken>,
}

/// The side and line number a `DiffLine` takes its syntax tokens from: its own
/// side by origin, except a Context line falls back to the old side when the new
/// side's content is entirely unavailable (§3: a whole-side fallback, not a
/// per-line one — a per-line miss degrades to no spans via the alignment guard
/// in `enrich_file_diffs`, never a fallback).
///
/// Both the needed-line collection and the token lookup answer from this one
/// rule, so a side is never parsed up to a line nothing will read.
enum TokenSource {
    Old(u32),
    New(u32),
}

fn token_source(line: &DiffLine, new_available: bool) -> Option<TokenSource> {
    match line.origin {
        DiffOrigin::Delete => line.old_lineno.map(TokenSource::Old),
        DiffOrigin::Add => line.new_lineno.map(TokenSource::New),
        DiffOrigin::Context => {
            if new_available {
                line.new_lineno.map(TokenSource::New)
            } else {
                line.old_lineno.map(TokenSource::Old)
            }
        }
        DiffOrigin::NoNewline => None,
    }
}

fn collect_linenos(
    hunks: &[DiffHunk],
    pick: impl Fn(&DiffLine) -> Option<u32>,
) -> std::collections::BTreeSet<u32> {
    hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .filter_map(pick)
        .collect()
}

/// How many lines above each needed line its parse window starts.
/// Parser state at a line is set by the nearest enclosing construct, not by
/// line 1, so a bounded window reproduces a full parse: measured against this
/// repo's own TypeScript and Rust, 0.059% of lines differ at this size.
const SYNTAX_LOOKBACK_LINES: u32 = 250;

/// The line ranges a side parses: each needed line opens a window
/// `SYNTAX_LOOKBACK_LINES` above itself, and windows that touch or overlap merge
/// into one, so the lines between distant hunks are never parsed.
fn parse_windows(needed: &std::collections::BTreeSet<u32>) -> Vec<(u32, u32)> {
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

/// Parse each window of `text` through its own highlighter, in order, so the
/// parser state at each needed line reflects the real content of the lines
/// above it in that window. Lines in a window that nothing displays are parsed
/// for their state and dropped; lines outside every window are never parsed.
fn build_side_lines<'a>(
    text: &'a str,
    ext: &str,
    needed: &std::collections::BTreeSet<u32>,
) -> HashMap<u32, SideLine<'a>> {
    let mut result = HashMap::new();
    let windows = parse_windows(needed);
    let parsed: u64 = windows
        .iter()
        .map(|&(start, end)| u64::from(end - start) + 1)
        .sum();
    if parsed > u64::from(MAX_SYNTAX_PARSE_LINES) {
        return result;
    }

    let mut lines = (1u32..).zip(text.split('\n'));
    for (start, end) in windows {
        let Some(mut highlighter) = syntax::create_highlighter(ext) else {
            return result;
        };

        for (lineno, raw_line) in lines.by_ref() {
            if lineno < start {
                continue;
            }

            let tokens = syntax::highlight_line_with(&mut highlighter, raw_line);
            if needed.contains(&lineno) {
                result.insert(
                    lineno,
                    SideLine {
                        content: raw_line,
                        tokens,
                    },
                );
            }
            if lineno == end {
                break;
            }
        }
    }

    result
}

/// The diff line's content with its one trailing `\n` stripped, so it can be
/// compared against a side line's content (never newline-terminated).
fn strip_diff_newline(content: &str) -> &str {
    content.strip_suffix('\n').unwrap_or(content)
}

/// Picks the side line a `DiffLine` should take syntax tokens from.
fn pick_side_line<'a, 'b>(
    line: &DiffLine,
    old_lines: Option<&'a HashMap<u32, SideLine<'b>>>,
    new_lines: Option<&'a HashMap<u32, SideLine<'b>>>,
    new_available: bool,
) -> Option<&'a SideLine<'b>> {
    let (lines, lineno) = match token_source(line, new_available)? {
        TokenSource::Old(n) => (old_lines, n),
        TokenSource::New(n) => (new_lines, n),
    };
    lines.and_then(|m| m.get(&lineno))
}

/// Enrich file diffs with word-level diff spans and syntax highlighting.
///
/// Syntax tokens come from each side's real file content (`sides`, parallel to
/// `file_diffs`), parsed by its own highlighter — never from the diff line
/// stream, which is not either file version's real content.
pub fn enrich_file_diffs(file_diffs: &mut [FileDiff], sides: &[SideContent]) {
    for (fd, side) in file_diffs.iter_mut().zip(sides.iter()) {
        let ext = syntax::extension_from_path(&fd.path);

        let new_available = side.new.is_some();
        let old_text = side.old.as_deref().map(String::from_utf8_lossy);
        let new_text = side.new.as_deref().map(String::from_utf8_lossy);
        let old_lines = old_text.as_deref().map(|text| {
            let needed =
                collect_linenos(&fd.hunks, |line| match token_source(line, new_available) {
                    Some(TokenSource::Old(n)) => Some(n),
                    _ => None,
                });

            build_side_lines(text, ext, &needed)
        });
        let new_lines = new_text.as_deref().map(|text| {
            let needed =
                collect_linenos(&fd.hunks, |line| match token_source(line, new_available) {
                    Some(TokenSource::New(n)) => Some(n),
                    _ => None,
                });

            build_side_lines(text, ext, &needed)
        });

        let word_diff_deadline = crate::word_spans::word_diff_budget();
        for hunk in &mut fd.hunks {
            let word_diff = compute_word_spans_for_hunk(&hunk.lines, word_diff_deadline);
            for (i, line) in hunk.lines.iter_mut().enumerate() {
                line.pairing = word_diff.pairing[i];
                let ws = &word_diff.spans[i];
                let syntax_tokens =
                    pick_side_line(line, old_lines.as_ref(), new_lines.as_ref(), new_available)
                        .filter(|sl| sl.content == strip_diff_newline(&line.content))
                        .map(|sl| sl.tokens.as_slice())
                        .unwrap_or_default();

                if !syntax_tokens.is_empty() || !ws.is_empty() {
                    let len = u32::try_from(line.content.len()).unwrap_or(u32::MAX);
                    line.spans = syntax::merge_spans(syntax_tokens, ws, len);
                    syntax::merged_spans_to_utf16(&mut line.spans, &line.content);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
