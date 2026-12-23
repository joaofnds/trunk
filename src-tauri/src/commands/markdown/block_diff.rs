//! Two versions of a document as aligned rows, one per top-level block.
//!
//! Which rows changed follows the plain-text line diff of the two sources, the
//! diff the Source view shows, mapped onto blocks by the lines each covers.

mod changed;
mod container_copy;
mod folding;
mod leaf_diff;
mod lines;
mod touched;
mod walk;

use super::blocks::extract_blocks;
use super::front_matter::{SourceLineRewrite, prepare_diff_source};
use crate::markup::Markup;
use folding::Window;
use lines::{LineDiff, Sides};
use serde::Serialize;
use touched::touched_blocks;
use trunk_git::blob_reader::RevSpec;
use ts_rs::TS;

/// One row of a rendered-markdown block diff, in document reading order.
///
/// Every row carries its 1-based inclusive source-line span, so the frontend can
/// budget hunk context by line distance as the Source view does. Spans count lines
/// of the after side. A removed row has none there, so it carries its before span
/// and the after-side line the deletion sits at.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DiffRow {
    Unchanged {
        html: Markup,
        /// The block's node kind (`heading`, `paragraph`, `list`, …), so the
        /// frontend's heading exception can tell an unchanged heading from an
        /// unchanged paragraph without re-parsing the html. Named `block_kind`,
        /// never `kind`, because `kind` is `DiffRow`'s own serde tag.
        block_kind: String,
        after_start: u32,
        after_end: u32,
    },
    Added {
        html: Markup,
        after_start: u32,
        after_end: u32,
    },
    Removed {
        html: Markup,
        before_start: u32,
        before_end: u32,
        after_anchor: u32,
    },
    Changed {
        before_html: Markup,
        after_html: Markup,
        before_span: [u32; 2],
        /// ONE copy of the block carrying both its del and its ins marks, which is
        /// what the inline view renders. `None` when no such copy can be built (a
        /// code block, a dense rewrite), and the view falls back to the
        /// before/after pair.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        merged_html: Option<Markup>,
        /// Whether the fragments already point at what changed, so the frontend
        /// can drop the block-level wash and let the tinted leaf carry the
        /// highlight alone. False on every row that has nothing to point at, which
        /// must keep the wash or render as two identical copies.
        #[serde(skip_serializing_if = "is_false")]
        #[ts(optional, as = "Option<_>")]
        has_tints: bool,
        /// Whether the two sides render to the same visible text. A rewrap
        /// changes the source lines but not one rendered word, so the row is
        /// `Changed` with nothing to tint, and the frontend says so instead of
        /// showing an unexplained block.
        #[serde(skip_serializing_if = "is_false")]
        #[ts(optional, as = "Option<_>")]
        renders_identically: bool,
        /// The hunk-mode copy of a changed container: `merged_html` with every
        /// run of unchanged leaves outside the context window removed. `None` for
        /// a block with no leaves, and whenever nothing was dropped, and the
        /// frontend then renders `merged_html` in both modes.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        hunk_merged_html: Option<Markup>,
        /// The same fold applied to the two split-column fragments. Absent
        /// under the same conditions as `hunk_merged_html`.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        hunk_before_html: Option<Markup>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        hunk_after_html: Option<Markup>,
        after_start: u32,
        after_end: u32,
    },
}

const fn is_false(b: &bool) -> bool {
    !*b
}

/// A rendered-markdown diff crossing IPC.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownDiff {
    pub rows: Vec<DiffRow>,
    /// Whether the sources differ only in what the rendered view cannot show, so
    /// every row is unchanged and the frontend explains why nothing is marked.
    pub whitespace_only: bool,
    /// The after side's changed source lines, in order. The frontend's
    /// row-level hunk fold measures context distance to these lines directly,
    /// rather than to a changed row's whole span.
    pub changed_lines: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(super) before_line_rewrite: Option<SourceLineRewrite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(super) after_line_rewrite: Option<SourceLineRewrite>,
}

/// Diff two markdown documents, one aligned row per top-level block, in reading
/// order.
///
/// Front matter is rewritten in both before the line diff, so line numbers and
/// blocks share one coordinate system. `asset_repo`, the paths and the revisions
/// are needed only to resolve each side's images; a renamed file's before side
/// lived at `old_path`. `ignore_whitespace` compares lines with all their
/// whitespace removed, as `git diff -w` does. `context_lines` is how far from a
/// changed line a part of a changed container stays in hunk mode.
#[must_use]
pub fn diff_markdown_blocks(
    before_md: &str,
    after_md: &str,
    asset_repo: &str,
    file_path: &str,
    old_path: Option<&str>,
    before_rev: &RevSpec,
    after_rev: &RevSpec,
    ignore_whitespace: bool,
    context_lines: u32,
) -> MarkdownDiff {
    let (before_text, before_line_rewrite) = prepare_diff_source(before_md);
    let (after_text, after_line_rewrite) = prepare_diff_source(after_md);
    let blocks = Sides {
        before: extract_blocks(
            &before_text,
            asset_repo,
            old_path.unwrap_or(file_path),
            before_rev,
        ),
        after: extract_blocks(&after_text, asset_repo, file_path, after_rev),
    };

    let lines = if ignore_whitespace {
        LineDiff::ignoring_whitespace(&before_text, &after_text)
    } else {
        LineDiff::new(&before_text, &after_text)
    };
    let changed = lines.changed();
    let touched = touched_blocks(&blocks, &lines, &changed, &before_text, &after_text);
    let window = Window {
        changed: &changed,
        context_lines,
    };
    let rows = walk::rows(&blocks, &touched.blocks, ignore_whitespace, &window);

    MarkdownDiff {
        whitespace_only: before_md != after_md
            && !touched.lost_an_edit
            && rows
                .iter()
                .all(|row| matches!(row, DiffRow::Unchanged { .. })),
        rows,
        changed_lines: changed.after.into_vec(),
        before_line_rewrite,
        after_line_rewrite,
    }
}
