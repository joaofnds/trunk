use std::collections::HashSet;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::blob_reader::RevSpec;

use super::blocks::{Block, extract_blocks};
use super::folding::DirtyLines;
use super::fragments::changed_fragments;
use super::front_matter::{SourceLineRewrite, prepare_diff_source};
use crate::markup::Markup;

/// One row of a rendered-markdown block diff, in document reading order.
///
/// Mirrors the frontend `DiffRow` union (serde `kind` tag). `Changed` always carries
/// its before/after fragments (the split columns) and, when one can be built, a
/// `merged_html`: ONE copy of the block carrying `md-word-*` del/ins marks, which is
/// what the inline view renders.
///
/// Every row carries its 1-based inclusive source-line span so the frontend can
/// budget hunk context by line distance, matching Source's `diff_context_lines`.
/// Spans live on the AFTER axis; `Removed` has no after side, so it carries its
/// before span plus `after_anchor` — the after-side line the deletion sits at —
/// keeping all context math on one axis.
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
        /// The suggestion-mode fragment: ONE copy of the block carrying del
        /// and ins marks (and red/green leaves for whole-item changes)
        /// together. `None` when no merged copy can be built — code blocks,
        /// dense rewrites, structural failures — and the merged view falls
        /// back to the before/after pair.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        merged_html: Option<Markup>,
        /// Whether the fragments already point at what changed, so the frontend
        /// can drop the block-level wash and let the tinted leaf carry the
        /// highlight alone. False on every row shape that has nothing to point
        /// at — code blocks, guard-rejected rewrites, a markup-only container
        /// edit — which must keep the wash or render as two identical copies.
        #[serde(skip_serializing_if = "is_false")]
        #[ts(optional, as = "Option<_>")]
        has_tints: bool,
        /// Whether the two sides render to the same visible text. A rewrap
        /// changes the source lines but not one rendered word, so the row is
        /// `Changed` with nothing to tint and would otherwise draw as an
        /// untinted paragraph the reader cannot tell from an unchanged one.
        /// The frontend says so instead of showing an unexplained block.
        #[serde(skip_serializing_if = "is_false")]
        #[ts(optional, as = "Option<_>")]
        renders_identically: bool,
        /// The hunk-mode copy of a changed CONTAINER: `merged_html` with every
        /// run of unchanged leaves outside the context window removed, so a
        /// twenty-item list whose one item changed does not render whole.
        /// `None` for single-leaf blocks, which have nothing to
        /// fold, and whenever nothing was dropped — the frontend then renders
        /// `merged_html` in both modes.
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
///
/// Carries the aligned rows plus whether the line diff found only changes the
/// rendered view cannot represent (whitespace between blocks) — every row
/// `Unchanged` yet the sources differ.
///
/// The frontend then explains the untinted state instead of claiming "No changes".
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownDiff {
    pub rows: Vec<DiffRow>,
    pub whitespace_only: bool,
    /// The after-axis source lines `dirty_lines` marked changed, sorted. The
    /// frontend's row-level hunk fold measures context distance to these
    /// lines directly, rather than to a changed row's whole span.
    pub changed_lines: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(super) before_line_rewrite: Option<SourceLineRewrite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(super) after_line_rewrite: Option<SourceLineRewrite>,
}

/// Diff two markdown documents, one aligned row per top-level block.
///
/// Rows come back in reading order. Their semantics derive from the plain-text
/// LINE diff of the two sources — the same diff Source mode shows — mapped onto blocks via sourcepos:
/// a block is dirty iff its line span intersects its side's changed lines. Both
/// texts are front-matter-rewritten BEFORE the line diff so line numbers and
/// sourcepos share one coordinate system. `repo`/`file`/`rev` are needed only to
/// resolve each side's images; a renamed file's before side lived at `old_path`,
/// so its images resolve from there. The frontend projects every layout from the rows.
/// `ignore_whitespace` compares line keys with ALL whitespace stripped — git's
/// `-w`, matching Source's `GIT_DIFF_IGNORE_WHITESPACE` — while the original
/// lines still classify blocks and render. `context_lines` is the hunk-mode
/// fold's budget, matching Source's `diff_context_lines`: a leaf inside a
/// changed container stays iff a source line of its own falls within that
/// many lines of a line `dirty_lines` marked changed.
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
    let differs = before_md != after_md;
    let (before_text, before_line_rewrite) = prepare_diff_source(before_md);
    let (after_text, after_line_rewrite) = prepare_diff_source(after_md);
    let before_path = old_path.unwrap_or(file_path);
    let before = extract_blocks(&before_text, asset_repo, before_path, before_rev);
    let after = extract_blocks(&after_text, asset_repo, file_path, after_rev);

    let ops = if ignore_whitespace {
        line_diff_ops(
            &strip_line_whitespace(&before_text),
            &strip_line_whitespace(&after_text),
        )
    } else {
        line_diff_ops(&before_text, &after_text)
    };
    let (before_lines, after_lines) = dirty_lines(&ops);
    let (mut before_dirty, before_dropped) = dirty_blocks(&before, &before_lines, &before_text);
    let (mut after_dirty, after_dropped) = dirty_blocks(&after, &after_lines, &after_text);
    propagate_dirty(
        &mut before_dirty,
        &mut after_dirty,
        &counterpart_pairs(&ops, &before, &after),
    );

    let dirty = DirtyLines {
        before: &before_lines,
        after: &after_lines,
    };
    let rows = emit_rows(
        &before,
        &before_dirty,
        &after,
        &after_dirty,
        ignore_whitespace,
        &dirty,
        context_lines,
    );
    let whitespace_only = differs
        && !before_dropped
        && !after_dropped
        && rows.iter().all(|r| matches!(r, DiffRow::Unchanged { .. }));
    let mut changed_lines: Vec<u32> = after_lines.into_iter().collect();
    changed_lines.sort_unstable();
    MarkdownDiff {
        rows,
        whitespace_only,
        changed_lines,
        before_line_rewrite,
        after_line_rewrite,
    }
}

pub(super) fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Each line with every whitespace character removed — the ignore-whitespace
/// comparison keys. Line count is preserved, so the diff ops' indices stay in
/// the original text's line coordinates.
fn strip_line_whitespace(text: &str) -> String {
    text.lines()
        .map(|l| l.chars().filter(|c| !c.is_whitespace()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The one line diff a direction gets. Both the dirty flags and the counterpart
/// pairs read these ops, so they cannot disagree about which lines are equal —
/// under `ignore_whitespace` the caller passes the whitespace-stripped texts,
/// and a second diff of the originals would answer that question differently.
pub(super) fn line_diff_ops(before_text: &str, after_text: &str) -> Vec<similar::DiffOp> {
    similar::TextDiff::from_lines(before_text, after_text)
        .ops()
        .to_vec()
}

/// The 1-based line numbers the plain-text line diff marks changed on each side:
/// Delete lines on before, Insert lines on after, Replace on both.
fn dirty_lines(ops: &[similar::DiffOp]) -> (HashSet<u32>, HashSet<u32>) {
    let mut before_lines = HashSet::new();
    let mut after_lines = HashSet::new();
    for op in ops {
        match *op {
            similar::DiffOp::Equal { .. } => {}
            similar::DiffOp::Delete {
                old_index, old_len, ..
            } => {
                before_lines.extend(
                    (old_index + 1..=old_index + old_len)
                        .map(|l| u32::try_from(l).unwrap_or(u32::MAX)),
                );
            }
            similar::DiffOp::Insert {
                new_index, new_len, ..
            } => {
                after_lines.extend(
                    (new_index + 1..=new_index + new_len)
                        .map(|l| u32::try_from(l).unwrap_or(u32::MAX)),
                );
            }
            similar::DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                before_lines.extend(
                    (old_index + 1..=old_index + old_len)
                        .map(|l| u32::try_from(l).unwrap_or(u32::MAX)),
                );
                after_lines.extend(
                    (new_index + 1..=new_index + new_len)
                        .map(|l| u32::try_from(l).unwrap_or(u32::MAX)),
                );
            }
        }
    }
    (before_lines, after_lines)
}

/// The block whose sourcepos span contains `line`, if any. Blocks are disjoint
/// and in document order, so the only candidate is the last one starting at or
/// before it — a binary search, never a scan (a root-commit view asks this of
/// every line in the file).
fn block_at(blocks: &[Block], line: u32) -> Option<usize> {
    let next = blocks.partition_point(|b| b.start_line <= line);
    (next > 0 && line <= blocks[next - 1].end_line).then(|| next - 1)
}

/// Which before block each after block is the same block as, read off the line
/// diff's own `Equal` ops: two blocks are counterparts when some line pair the
/// diff called equal falls inside both. Not a 1:1 map — a shifted boundary pairs
/// one block against two on the other side, which is the merge/split case the
/// walk already demotes. A block the diff never called equal to anything (a
/// wholly new or wholly deleted block) appears in no pair, which is what keeps
/// `emit_rows`' one-sided advance correct for it.
pub(super) fn counterpart_pairs(
    ops: &[similar::DiffOp],
    before: &[Block],
    after: &[Block],
) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    for op in ops {
        let similar::DiffOp::Equal {
            old_index,
            new_index,
            len,
        } = *op
        else {
            continue;
        };

        for k in 0..len {
            let before_line = u32::try_from(old_index + 1 + k).unwrap_or(u32::MAX);
            let after_line = u32::try_from(new_index + 1 + k).unwrap_or(u32::MAX);
            if let (Some(bi), Some(ai)) =
                (block_at(before, before_line), block_at(after, after_line))
            {
                pairs.push((bi, ai));
            }
        }
    }

    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

/// Dirty both ends of every counterpart pair. `emit_rows` walks the two sides
/// with one cursor each and advances a side alone when its block is dirty, so an
/// edit dirty on one side only leaves the cursors a block apart for the rest of
/// the document and no later pair can anchor. Iterating to a fixpoint matters
/// because a boundary shift chains pairs together; the cap turns a pair list
/// that somehow never settles into a bounded no-op rather than a hang. Flags are
/// only ever set, so `dirty_blocks`' orphan marking survives untouched.
fn propagate_dirty(before_dirty: &mut [bool], after_dirty: &mut [bool], pairs: &[(usize, usize)]) {
    for _ in 0..=pairs.len() {
        let mut spread = false;
        for &(bi, ai) in pairs {
            if before_dirty[bi] != after_dirty[ai] {
                before_dirty[bi] = true;
                after_dirty[ai] = true;
                spread = true;
            }
        }

        if !spread {
            return;
        }
    }
}

/// Which blocks a side's dirty lines touch: a block is dirty iff its sourcepos
/// span intersects the dirty set. Dirty lines outside every span (blank lines
/// between blocks, link-reference definitions, suppressed front matter) are
/// orphans: whitespace-only orphans are ignored — rendered output cannot
/// represent them — and any other orphan marks the nearest following block
/// (the preceding one at EOF) so the change stays visible somewhere. The
/// second return says a non-whitespace orphan had NO block to land on (a
/// zero-block doc): the edit is dropped from the rows, and the caller must
/// not label the diff whitespace-only.
fn dirty_blocks(blocks: &[Block], dirty: &HashSet<u32>, text: &str) -> (Vec<bool>, bool) {
    let mut flags: Vec<bool> = blocks
        .iter()
        .map(|b| (b.start_line..=b.end_line).any(|l| dirty.contains(&l)))
        .collect();
    let mut dropped_edit = false;
    let lines: Vec<&str> = text.lines().collect();
    for &line in dirty {
        if block_at(blocks, line).is_some() {
            continue;
        }
        if lines[line as usize - 1].trim().is_empty() {
            continue;
        }

        // The orphan rule's "nearest following block": the same partition point
        // `block_at` just rejected, now read as the block after the gap.
        let next = blocks.partition_point(|b| b.start_line <= line);
        match flags.get_mut(next) {
            Some(flag) => *flag = true,
            None => match flags.last_mut() {
                Some(last) => *last = true,
                None => dropped_edit = true,
            },
        }
    }
    (flags, dropped_edit)
}

/// Walk both block lists in document order. Clean blocks with identical kind +
/// markdown source are the anchors, emitted `Unchanged`; between anchors the
/// accumulated dirty runs pair positionally — Source's delete/add-run pairing.
/// An equal-`kind` pair merges into `Changed` via `changed_fragments`; a kind
/// mismatch or unpaired excess stays `Removed`/`Added`. A clean pair whose
/// identity differs (block boundaries shifted across an equal region) demotes
/// to the dirty runs rather than misaligning every anchor after it. Identity is
/// the raw source, never rendered html — html embeds each side's rev in image
/// URLs, so identical markdown renders differently per side. Under
/// `ignore_whitespace` identity is whitespace-stripped to match the line keys:
/// a pair the stripped diff called clean must anchor, not demote to `Changed`.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn emit_rows(
    before: &[Block],
    before_dirty: &[bool],
    after: &[Block],
    after_dirty: &[bool],
    ignore_whitespace: bool,
    dirty: &DirtyLines<'_>,
    context_lines: u32,
) -> Vec<DiffRow> {
    let sources_match = |b: &Block, a: &Block| {
        if ignore_whitespace {
            b.source
                .chars()
                .filter(|c| !c.is_whitespace())
                .eq(a.source.chars().filter(|c| !c.is_whitespace()))
        } else {
            b.source == a.source
        }
    };
    // Only ever an AFTER-side block: `Unchanged` publishes after-axis spans, and
    // a before block's lines in those fields is exactly the axis violation the
    // tail arms below used to commit.
    let unchanged = |a: &Block| DiffRow::Unchanged {
        html: a.html.clone(),
        block_kind: a.kind.clone(),
        after_start: a.start_line,
        after_end: a.end_line,
    };

    let mut rows = Vec::new();
    let mut before_run: Vec<&Block> = Vec::new();
    let mut after_run: Vec<&Block> = Vec::new();
    // The last after-side line consumed by an anchor — where a deletion with no
    // after-side content at all anchors its context math.
    let mut after_cursor: u32 = 0;
    let (mut i, mut j) = (0, 0);
    while i < before.len() || j < after.len() {
        if i < before.len() && before_dirty[i] {
            before_run.push(&before[i]);
            i += 1;
            continue;
        }
        if j < after.len() && after_dirty[j] {
            after_run.push(&after[j]);
            j += 1;
            continue;
        }
        match (before.get(i), after.get(j)) {
            (Some(b), Some(a)) if b.kind == a.kind && sources_match(b, a) => {
                flush_runs(
                    &mut rows,
                    &mut before_run,
                    &mut after_run,
                    a.start_line,
                    dirty,
                    context_lines,
                );
                rows.push(unchanged(a));
                after_cursor = a.end_line;
                i += 1;
                j += 1;
            }
            (Some(b), Some(a)) => {
                before_run.push(b);
                after_run.push(a);
                i += 1;
                j += 1;
            }
            // A clean block whose counterpart side is exhausted is never a valid
            // anchor — its equal lines live inside an already-consumed block on
            // the other side (boundary shift across an equal region). Demote it,
            // like the mismatched-pair arm above.
            (Some(b), None) => {
                before_run.push(b);
                i += 1;
            }
            (None, Some(a)) => {
                after_run.push(a);
                j += 1;
            }
            (None, None) => unreachable!("loop condition guarantees one side has blocks left"),
        }
    }
    flush_runs(
        &mut rows,
        &mut before_run,
        &mut after_run,
        after_cursor + 1,
        dirty,
        context_lines,
    );
    rows
}

/// Pair a dirty before-run with a dirty after-run positionally and append the
/// resulting rows, clearing both runs. A `Removed` paired against a different
/// kind anchors at its partner's after-side start; unpaired excess anchors at
/// the run's last after-side line, or — when the run has none — at
/// `deletion_anchor`: the after-side line the deletion sits at (the upcoming
/// anchor's start, or one past the last consumed after line at EOF).
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn flush_runs(
    rows: &mut Vec<DiffRow>,
    before_run: &mut Vec<&Block>,
    after_run: &mut Vec<&Block>,
    deletion_anchor: u32,
    dirty: &DirtyLines<'_>,
    context_lines: u32,
) {
    let paired = before_run.len().min(after_run.len());
    for k in 0..paired {
        let b = before_run[k];
        let a = after_run[k];
        if b.kind == a.kind {
            let cf = changed_fragments(b, a, dirty, context_lines);
            rows.push(DiffRow::Changed {
                before_html: cf.before_html,
                after_html: cf.after_html,
                before_span: [b.start_line, b.end_line],
                merged_html: cf.merged_html,
                hunk_merged_html: cf.hunk_merged_html,
                hunk_before_html: cf.hunk_before_html,
                hunk_after_html: cf.hunk_after_html,
                has_tints: cf.has_tints,
                renders_identically: cf.renders_identically,
                after_start: a.start_line,
                after_end: a.end_line,
            });
        } else {
            rows.push(DiffRow::Removed {
                html: b.html.clone(),
                before_start: b.start_line,
                before_end: b.end_line,
                after_anchor: a.start_line,
            });
            rows.push(DiffRow::Added {
                html: a.html.clone(),
                after_start: a.start_line,
                after_end: a.end_line,
            });
        }
    }
    let excess_anchor = after_run.last().map_or(deletion_anchor, |a| a.end_line);
    for b in &before_run[paired..] {
        rows.push(DiffRow::Removed {
            html: b.html.clone(),
            before_start: b.start_line,
            before_end: b.end_line,
            after_anchor: excess_anchor,
        });
    }
    for a in &after_run[paired..] {
        rows.push(DiffRow::Added {
            html: a.html.clone(),
            after_start: a.start_line,
            after_end: a.end_line,
        });
    }
    before_run.clear();
    after_run.clear();
}

/// A block whose rendered HTML carries no visible text, shown as its raw
/// markdown source instead. Sanitization strips raw HTML (`render.unsafe` is
/// off, by design), so a `<details>` section or an `<examples>` wrapper renders
/// to nothing at all: a changed one reached the reader as two empty tinted
/// blocks, and an unchanged one as a gap in the document.
///
/// The source is escaped into the same `<pre><code>` shell fenced code already
/// uses, with no language class: the block's language is unknown, so it gets
/// the code block's presentation without a highlighter's guess.
pub(super) fn source_fallback(source: &str) -> String {
    let mut escaped = String::new();
    comrak::html::escape(&mut escaped, source).expect("escaping to a String cannot fail");
    format!("<pre><code>{escaped}</code></pre>\n")
}
