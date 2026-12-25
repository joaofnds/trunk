use super::asking;
use crate::commands::markdown::{
    MarkdownDiff, MarkdownDiffRequest, MarkdownRow, diff_markdown_blocks,
};
use trunk_git::blob_reader::RevSpec;

pub(crate) fn diff_md(before: &str, after: &str) -> MarkdownDiff {
    diff_markdown_blocks(before, after, &edit_of_a_document())
}

pub(crate) fn diff_md_ignoring_whitespace(before: &str, after: &str) -> MarkdownDiff {
    let request = MarkdownDiffRequest {
        ignore_whitespace: true,
        ..edit_of_a_document()
    };

    diff_markdown_blocks(before, after, &request)
}

pub(crate) fn diff_md_context(before: &str, after: &str, context_lines: u32) -> MarkdownDiff {
    let request = MarkdownDiffRequest {
        context_lines,
        ..edit_of_a_document()
    };

    diff_markdown_blocks(before, after, &request)
}

fn edit_of_a_document() -> MarkdownDiffRequest {
    asking("d.md", RevSpec::Head, RevSpec::WorkingTree)
}

pub(crate) fn diff_rows(before: &str, after: &str) -> Vec<MarkdownRow> {
    diff_md(before, after).rows
}

/// One letter per row in reading order: Unchanged, Added, Removed, Changed.
pub(crate) fn kinds(rows: &[MarkdownRow]) -> String {
    rows.iter().map(kind).collect()
}

const fn kind(row: &MarkdownRow) -> char {
    match row {
        MarkdownRow::Unchanged { .. } => 'U',
        MarkdownRow::Added { .. } => 'A',
        MarkdownRow::Removed { .. } => 'R',
        MarkdownRow::Changed { .. } => 'C',
    }
}

/// Each row's letter and the lines it covers. A removed row covers lines of the before
/// side, and names the line of the after side it sits at.
pub(crate) fn outline(rows: &[MarkdownRow]) -> Vec<String> {
    rows.iter()
        .map(|row| match row {
            MarkdownRow::Unchanged {
                after_start,
                after_end,
                ..
            }
            | MarkdownRow::Added {
                after_start,
                after_end,
                ..
            }
            | MarkdownRow::Changed {
                after_start,
                after_end,
                ..
            } => format!("{} {after_start}-{after_end}", kind(row)),
            MarkdownRow::Removed {
                before_start,
                before_end,
                after_anchor,
                ..
            } => format!("R {before_start}-{before_end} at {after_anchor}"),
        })
        .collect()
}
