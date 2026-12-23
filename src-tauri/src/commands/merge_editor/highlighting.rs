//! Presentation spans for the exact lines shown in the merge editor.

use super::on_repository;
use crate::file_diff::LinePairing;
use crate::syntax::{self, MergedSpan};
use crate::word_spans::{self, WordDiffDeadline, WordSpan};
use serde::Serialize;
use std::time::Instant;
use syntect::easy::HighlightLines;
use trunk_git::conflicted_file::MergeRegion;
use trunk_git::error::TrunkError;
use ts_rs::TS;

/// Decorated merge editor lines, keyed by their one-based number in a pane.
pub type MergeLineSpans = std::collections::BTreeMap<usize, Vec<MergedSpan>>;

/// For each refined conflict, the Incoming partner of each Current line.
pub type MergePartners = std::collections::BTreeMap<usize, Vec<Option<usize>>>;

#[derive(Debug, Default, Serialize, Clone, TS)]
pub struct MergePresentation {
    #[serde(skip_serializing_if = "MergePartners::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub conflict_partners: MergePartners,
    #[serde(skip_serializing_if = "MergeLineSpans::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub ours_spans: MergeLineSpans,
    #[serde(skip_serializing_if = "MergeLineSpans::is_empty")]
    #[ts(optional, as = "Option<_>")]
    pub theirs_spans: MergeLineSpans,
}

/// Color the current editable result using the same bounded parser as its sources.
/// The supplied path selects a grammar. This command does not read the file.
///
/// # Errors
///
/// Returns a spawn error if the highlighting task cannot be joined.
#[tauri::command]
pub async fn highlight_merge_output(
    activity: crate::activity::Activity,
    file_path: String,
    text: String,
) -> Result<Option<MergeLineSpans>, TrunkError> {
    on_repository::blocking(&activity, move || Ok(syntax_for_text(&file_path, &text))).await
}

// Two side parsers run on the first read, and edits can request another parse
// for Output. Bound each pane independently and stop at the first skipped line
// because syntax on later lines depends on its parser state.
const MAX_LINES: usize = 1_000;
const MAX_BYTES: usize = 128 * 1024;
const MAX_LINE_BYTES: usize = 2_000;

struct Pane {
    parser: Option<HighlightLines<'static>>,
    number: usize,
    remaining_bytes: usize,
    spans: MergeLineSpans,
}

impl Pane {
    fn new(file_path: &str) -> Self {
        Self {
            parser: syntax::create_highlighter(syntax::extension_from_path(file_path)),
            number: 0,
            remaining_bytes: MAX_BYTES,
            spans: MergeLineSpans::new(),
        }
    }

    fn line(&mut self, line: &str, words: &[WordSpan]) {
        self.number += 1;
        if self.number > MAX_LINES || line.len() > self.remaining_bytes.min(MAX_LINE_BYTES) {
            self.parser = None;
        }
        let tokens = self.parser.as_mut().map_or_else(Vec::new, |parser| {
            self.remaining_bytes -= line.len();
            syntax::highlight_line_with(parser, line)
        });
        if tokens.is_empty() && words.is_empty() {
            return;
        }
        let mut spans = syntax::merge_spans(
            &tokens,
            words,
            u32::try_from(line.len()).unwrap_or(u32::MAX),
        );
        syntax::merged_spans_to_utf16(&mut spans, line);
        self.spans.insert(self.number, spans);
    }

    fn region(&mut self, lines: &[String], words: &[Vec<WordSpan>]) {
        if self.parser.is_none() && words.is_empty() {
            self.number += lines.len();
            return;
        }
        for (i, line) in lines.iter().enumerate() {
            self.line(line, words.get(i).map_or(&[], Vec::as_slice));
        }
    }
}

fn syntax_for_text(file_path: &str, text: &str) -> Option<MergeLineSpans> {
    let mut pane = Pane::new(file_path);
    pane.parser.as_ref()?;
    for line in text.split('\n') {
        if pane.parser.is_none() {
            break;
        }
        pane.line(line, &[]);
    }
    Some(pane.spans)
}

pub(super) fn sides(file_path: &str, regions: &[MergeRegion]) -> MergePresentation {
    let mut ours = Pane::new(file_path);
    let mut theirs = Pane::new(file_path);
    // Only word refinement spends this file-wide budget. Parsing context
    // between conflicts must not starve the next comparison.
    let mut remaining = word_spans::WORD_DIFF_BUDGET;
    let mut conflict_partners = MergePartners::new();
    for (index, region) in regions.iter().enumerate() {
        match region {
            MergeRegion::Merged {
                ours_lines,
                theirs_lines,
                ..
            } => {
                ours.region(ours_lines, &[]);
                theirs.region(theirs_lines, &[]);
            }
            MergeRegion::Conflict {
                ours_lines,
                theirs_lines,
            } => {
                let start = Instant::now();
                let deadline = WordDiffDeadline::at(start + remaining);
                let words = word_spans::for_conflict(ours_lines, theirs_lines, &deadline);
                remaining = remaining.saturating_sub(start.elapsed());
                let spans = words.as_ref().map_or(&[][..], |diff| diff.spans.as_slice());
                let (old, new) = spans.split_at(ours_lines.len().min(spans.len()));
                ours.region(ours_lines, old);
                theirs.region(theirs_lines, new);
                if let Some(diff) = words
                    && diff.pairing[0] != LinePairing::Unknown
                {
                    let partners = diff.pairing[..ours_lines.len()]
                        .iter()
                        .map(|verdict| match verdict {
                            LinePairing::Partner { line } => {
                                Some(*line as usize - ours_lines.len())
                            }
                            _ => None,
                        })
                        .collect();
                    conflict_partners.insert(index, partners);
                }
            }
        }
    }
    MergePresentation {
        ours_spans: ours.spans,
        theirs_spans: theirs.spans,
        conflict_partners,
    }
}

#[cfg(test)]
mod tests;
