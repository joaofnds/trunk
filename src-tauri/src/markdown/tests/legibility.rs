mod tests;

use super::fixtures::ChangedBlock;
use crate::markdown::MarkdownRow;
use crate::markdown::legibility::{shows_nothing, visible};
use crate::markdown::tokens::{Token, tag_name, tokenize};
use crate::markdown::word_merge::strip_asset_rev;
use crate::markup::{MD_TINT_CLASSES, MD_WORD_CLASSES};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Violation {
    EmptyColumn,
    Unmarked,
    UnmarkedColumns,
    EmptiedFold,
    FoldedMarks,
}

/// This is the rendered view's acceptance criterion written as a check. The pipeline
/// satisfies it and never consults it.
pub(crate) fn illegible_rows(rows: &[MarkdownRow]) -> Vec<(usize, Violation)> {
    rows.iter()
        .enumerate()
        .filter_map(|(row, changed)| Some((row, ChangedBlock::of(changed)?)))
        .flat_map(|(row, block)| {
            violations(&block)
                .into_iter()
                .map(move |violation| (row, violation))
        })
        .collect()
}

pub(super) fn violations(block: &ChangedBlock) -> Vec<Violation> {
    let rules = [
        (has_an_empty_column(block), Violation::EmptyColumn),
        (says_nothing_changed(block), Violation::Unmarked),
        (marks_only_the_merge(block), Violation::UnmarkedColumns),
        (folds_to_nothing(block), Violation::EmptiedFold),
        (folds_every_mark_away(block), Violation::FoldedMarks),
    ];

    rules
        .into_iter()
        .filter(|(broken, _)| *broken)
        .map(|(_, violation)| violation)
        .collect()
}

fn has_an_empty_column(block: &ChangedBlock) -> bool {
    block.before.trim().is_empty() || block.after.trim().is_empty()
}

fn says_nothing_changed(block: &ChangedBlock) -> bool {
    let shows_a_mark = block.merged.as_deref().map_or_else(
        || marks(&block.before) + marks(&block.after) > 0,
        |merged| marks(merged) > 0,
    );
    let says_it_reads_the_same = block.renders_identically && !shows_nothing(&block.after);
    let pair_differs = block.merged.is_none()
        && look(&block.before) != look(&block.after)
        && !shows_nothing(&block.before)
        && !shows_nothing(&block.after);

    !has_an_empty_column(block)
        && !shows_a_mark
        && !block.has_tints
        && !says_it_reads_the_same
        && !pair_differs
}

/// The page shows no link address, and an image may come from another revision unchanged.
fn look(html: &str) -> Vec<String> {
    tokenize(&strip_asset_rev(html))
        .into_iter()
        .filter_map(|token| match token {
            Token::Space(_) => None,
            Token::Tag(tag) if tag_name(&tag) == "a" => Some(tag_name(&tag)),
            Token::Tag(shown) | Token::Word(shown) => Some(shown),
        })
        .collect()
}

fn marks_only_the_merge(block: &ChangedBlock) -> bool {
    let after_words = visible(&block.after);
    let columns_share_a_word = visible(&block.before)
        .iter()
        .any(|word| after_words.contains(word));

    block.merged.as_deref().is_some_and(|m| marks(m) > 0)
        && marks(&block.before) + marks(&block.after) == 0
        && !block.renders_identically
        && columns_share_a_word
}

fn folds_to_nothing(block: &ChangedBlock) -> bool {
    folds_away(block, |html| !shows_nothing(html))
}

fn folds_every_mark_away(block: &ChangedBlock) -> bool {
    folds_away(block, |html| marks(html) > 0)
}

fn folds_away(block: &ChangedBlock, holds: impl Fn(&str) -> bool) -> bool {
    match (&block.folded, &block.merged) {
        (Some(folded), Some(merged)) => holds(merged) && !holds(folded),
        _ => false,
    }
}

pub(super) fn marks(html: &str) -> usize {
    MD_WORD_CLASSES
        .iter()
        .chain(MD_TINT_CLASSES)
        .map(|class| html.matches(&format!("class=\"{class}\"")).count())
        .sum()
}
