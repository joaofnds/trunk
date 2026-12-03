// Markdown rendering, plus the Tauri-facing half of the blob reads it depends on.
// The sandboxed resolver itself — `RevSpec` and the working-tree path-escape
// guard — is `trunk_git::blob_reader`, so the security boundary can be read on its own.
// What stays here needs the adapter layer: `read_file_at_from_state` resolves an
// open repo out of `RepoState`, and `Asset::parse` / `resolve_trunk_asset`
// decode the `trunk-asset://` URLs the protocol handler (wired in lib.rs) serves
// for local images.

use crate::state::{OpenRepos, RepoState};
use crate::syntax;
use comrak::adapters::SyntaxHighlighterAdapter;
use comrak::nodes::NodeValue;
use serde::Serialize;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as FmtWrite;
use std::path::Path;
use std::sync::Mutex;
use tauri::State;
use trunk_git::blob_reader::{RevSpec, read_file_at_inner};
use trunk_git::error::TrunkError;

/// Block-diff cache keyed `(repo, file, before-oid, after-oid)`.
///
/// Only commit-vs-commit diffs are cached (both revs immutable); any
/// working-tree/index side is recomputed on every `repo-changed`. `cache_put` bounds it
/// at cap-128, dropping the whole map on overflow. Registered as Tauri managed state in
/// lib.rs.
#[derive(Default)]
pub struct MarkdownDiffCache(pub Mutex<HashMap<String, MarkdownDiff>>);

const MARKDOWN_CACHE_CAP: usize = 128;

/// Insert into the render cache, bounding its size. Rendered HTML is cheap to
/// recompute, so on overflow we drop the whole cache rather than track LRU order
/// (no dependency, fewest elements) — a rare full miss beats unbounded growth.
fn cache_put<V>(map: &mut HashMap<String, V>, key: String, value: V) {
    if map.len() >= MARKDOWN_CACHE_CAP {
        map.clear();
    }
    map.insert(key, value);
}

/// The `syn-*` CSS classes `syntax::color_to_css_class` emits. Ammonia is told to
/// allow exactly these on `<span>` so fenced-code highlighting survives sanitization
/// while any other class an attacker injects is stripped.
const SYN_CLASSES: &[&str] = &[
    "syn-keyword",
    "syn-string",
    "syn-comment",
    "syn-number",
    "syn-function",
    "syn-type",
    "syn-variable",
    "syn-punctuation",
    "syn-attribute",
    "syn-property",
];

/// The tint classes the table/list post-pass injects onto `<tr>`/`<li>` inside a
/// changed container fragment. Allowlisted so they survive sanitization; the
/// fixed strings can't smuggle anything else past ammonia. Block-level tints live
/// on the frontend wrapper, outside the sanitized fragment (grill §D4). Mirrors
/// Source: a modified leaf is removed-on-before / added-on-after, no third state.
const MD_TINT_CLASSES: &[&str] = &["md-added", "md-removed"];

/// The word-level diff classes the `html_token_merge` emission injects onto
/// `<del>`/`<ins>`. `del`/`ins` are in ammonia's default tag set, but the class
/// attribute is stripped without this allowlist — so the fixed strings survive
/// while any other class is dropped. Keyed strictly on these classes (never bare
/// `<del>`/`<ins>`) so an author's `~~strikethrough~~` is never tinted (invariant §5).
const MD_WORD_CLASSES: &[&str] = &["md-word-delete", "md-word-add"];

/// The class `drop_leaves` puts on the marker element it splices in for each
/// gap a fold left, on a `<li>` or a `<tr>` depending on the container. Its
/// text is not real content — `visible()` must not count it, or a fold that
/// dropped every leaf and left only its own note would slip past the
/// fold-emptied-a-block gate.
const FOLD_NOTE_CLASS: &str = "rendered-fold-note";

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
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DiffRow {
    Unchanged {
        html: String,
        /// The block's node kind (`heading`, `paragraph`, `list`, …), so the
        /// frontend's heading exception can tell an unchanged heading from an
        /// unchanged paragraph without re-parsing the html. Named `block_kind`,
        /// never `kind`, because `kind` is `DiffRow`'s own serde tag.
        block_kind: String,
        after_start: u32,
        after_end: u32,
    },
    Added {
        html: String,
        after_start: u32,
        after_end: u32,
    },
    Removed {
        html: String,
        before_start: u32,
        before_end: u32,
        after_anchor: u32,
    },
    Changed {
        before_html: String,
        after_html: String,
        before_span: [u32; 2],
        /// The suggestion-mode fragment: ONE copy of the block carrying del
        /// and ins marks (and red/green leaves for whole-item changes)
        /// together. `None` when no merged copy can be built — code blocks,
        /// dense rewrites, structural failures — and the merged view falls
        /// back to the before/after pair.
        #[serde(skip_serializing_if = "Option::is_none")]
        merged_html: Option<String>,
        /// Whether the fragments already point at what changed, so the frontend
        /// can drop the block-level wash and let the tinted leaf carry the
        /// highlight alone. False on every row shape that has nothing to point
        /// at — code blocks, guard-rejected rewrites, a markup-only container
        /// edit — which must keep the wash or render as two identical copies.
        #[serde(skip_serializing_if = "is_false")]
        has_tints: bool,
        /// Whether the two sides render to the same visible text. A rewrap
        /// changes the source lines but not one rendered word, so the row is
        /// `Changed` with nothing to tint and would otherwise draw as an
        /// untinted paragraph the reader cannot tell from an unchanged one.
        /// The frontend says so instead of showing an unexplained block.
        #[serde(skip_serializing_if = "is_false")]
        renders_identically: bool,
        /// The hunk-mode copy of a changed CONTAINER: `merged_html` with every
        /// run of unchanged leaves outside the context window removed, so a
        /// twenty-item list whose one item changed does not render whole
        /// (TRUNK-93). `None` for single-leaf blocks, which have nothing to
        /// fold, and whenever nothing was dropped — the frontend then renders
        /// `merged_html` in both modes.
        #[serde(skip_serializing_if = "Option::is_none")]
        hunk_merged_html: Option<String>,
        /// The same fold applied to the two split-column fragments. Absent
        /// under the same conditions as `hunk_merged_html`.
        #[serde(skip_serializing_if = "Option::is_none")]
        hunk_before_html: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        hunk_after_html: Option<String>,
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
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkdownDiff {
    pub rows: Vec<DiffRow>,
    pub whitespace_only: bool,
    /// The after-axis source lines `dirty_lines` marked changed, sorted. The
    /// frontend's row-level hunk fold measures context distance to these
    /// lines directly, rather than to a changed row's whole span.
    pub changed_lines: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    before_line_rewrite: Option<SourceLineRewrite>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after_line_rewrite: Option<SourceLineRewrite>,
}

/// How rendered source positions differ from Git's line numbers on one side.
#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum SourceLineRewrite {
    FrontMatter {
        source_lines: usize,
        rendered_lines: usize,
    },
    Unsupported,
}

/// A top-level block reduced to what the diff needs: its node kind (the pairing
/// gate — a paragraph never merges with a heading), its rendered, sanitized HTML
/// fragment, and its 1-based inclusive sourcepos line span (how the line diff's
/// dirty lines map onto blocks). Multi-leaf containers (table, list) also carry
/// their leaf rows/items and a sourcepos-annotated fragment, so a container
/// classified `Changed` can tint just the changed `<tr>`/`<li>` inside.
struct Block {
    kind: String,
    html: String,
    /// Raw (pre-sanitize) comrak HTML for the word-level merge. Populated only for
    /// single-leaf blocks (paragraph, heading); empty for containers, which merge
    /// via their `sourcepos_html` leaf-tint path instead. Never serialized.
    raw_html: String,
    /// The block's raw markdown lines — its rev-INDEPENDENT identity. Anchor
    /// matching compares this, never `html`: rendered html embeds each side's
    /// rev in image URLs, so identical markdown renders differently per side.
    source: String,
    leaves: Vec<Leaf>,
    sourcepos_html: String,
    start_line: u32,
    end_line: u32,
}

/// A direct-child leaf of a container (a table row or list item): its signature
/// for the inner diff, its `data-sourcepos` value, which uniquely identifies its
/// element in the sourcepos-annotated fragment so a tint or a word-marked
/// replacement lands on the right row, and its raw (pre-sanitize) HTML, the
/// word merge's input.
struct Leaf {
    signature: String,
    sourcepos: String,
    raw_html: String,
    /// The HTML tag this leaf renders as (`li`, `tr`). A one-item list gives the
    /// `<ul>` and its only `<li>` the SAME `data-sourcepos`, so a lookup keyed on
    /// sourcepos alone finds the container and tints or splices that instead of
    /// the item (TRUNK-112). Both lookups match tag and sourcepos together.
    tag: String,
    /// 1-based inclusive source-line span, read off the same comrak
    /// `Sourcepos` that `sourcepos` stringifies. The fold budgets context by
    /// line distance to a changed line, not by how many leaves away a leaf
    /// sits.
    start_line: u32,
    end_line: u32,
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

fn normalize_line_endings(text: &str) -> String {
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
fn line_diff_ops(before_text: &str, after_text: &str) -> Vec<similar::DiffOp> {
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
fn counterpart_pairs(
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

/// One atom of an HTML fragment for the word-level merge. A `Tag` is a full
/// `<…>` span with its attributes intact (so `<img src=… alt="a b">` never
/// shatters); `Word` is a run of non-space visible text; `Space` is a run of
/// whitespace. Concatenating every token's inner string reproduces the original
/// fragment byte-for-byte. `Hash + Ord` are derived so a `&[Token]` can be diffed
/// by `similar::capture_diff_slices` (the density guard) and the enum ordering is
/// variant-then-string.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Token {
    Tag(String),
    Word(String),
    Space(String),
}

/// Split a raw HTML fragment into atomic tokens. A `<` opens a tag that runs to
/// the next `>` (attributes and entities inside ride along untouched); the rest is
/// split into alternating whitespace `Space` runs and non-space `Word` runs. A `<`
/// with no closing `>` is treated as a trailing word so tokenization always
/// terminates and stays rejoinable.
fn tokenize(fragment: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut rest = fragment;
    while let Some(first) = rest.chars().next() {
        if first == '<' {
            if let Some(end) = rest.find('>') {
                let (tag, tail) = rest.split_at(end + 1);
                tokens.push(Token::Tag(tag.to_string()));
                rest = tail;
            } else {
                tokens.push(Token::Word(rest.to_string()));
                rest = "";
            }
        } else if first.is_whitespace() {
            let end = rest
                .find(|c: char| !c.is_whitespace())
                .unwrap_or(rest.len());
            let (space, tail) = rest.split_at(end);
            tokens.push(Token::Space(space.to_string()));
            rest = tail;
        } else {
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '<')
                .unwrap_or(rest.len());
            let (word, tail) = rest.split_at(end);
            tokens.push(Token::Word(word.to_string()));
            rest = tail;
        }
    }
    tokens
}

/// Inline elements whose open/close the word merge tracks as *context*: a del/ins
/// run must not straddle one, and a struck word keeps its wrapper (`<code>foo</code>`
/// rides inside the `<del>`). Any tag not listed here (block wrappers like `<p>`,
/// void tags) is passed through as opaque content and never enters the context stack.
const INLINE_TAGS: &[&str] = &[
    "a", "abbr", "b", "big", "cite", "code", "del", "em", "i", "ins", "kbd", "mark", "q", "s",
    "samp", "small", "span", "strong", "sub", "sup", "time", "tt", "u", "var",
];

/// Void / self-contained tags that never open a context (they have no matching
/// close). Treated as opaque passthrough content, diffable like a word.
const VOID_TAGS: &[&str] = &[
    "area", "br", "col", "embed", "hr", "img", "input", "source", "wbr",
];

enum TagClass {
    InlineOpen,
    InlineClose,
    Passthrough,
}

/// Size caps above which the word merge falls back to the block-level pair instead
/// of diffing. Mirrors the Source word-diff guards (`diff.rs`: 500-char lines, 40
/// pairs) in spirit — an unguarded `similar` word-diff on a large rewrite was a
/// measured cost, and the working-tree path re-runs on every save.
const MAX_MERGE_BYTES: usize = 20_000;
const MAX_MERGE_TOKENS: usize = 2_000;

/// The lowercase element name of a tag string (`<a href="x">` → `a`, `</strong>` → `strong`).
fn tag_name(tag: &str) -> String {
    tag.trim_start_matches('<')
        .trim_start_matches('/')
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Categorize a full `<…>` tag string for the context stack. Self-closing (`<x/>`),
/// declarations (`<!…>`), void tags, and any non-inline element are passthrough
/// content; only paired inline elements open/close context.
fn classify_tag(tag: &str) -> TagClass {
    let inner = tag.trim_start_matches('<').trim_end_matches('>');
    if inner.starts_with('!') || inner.ends_with('/') {
        return TagClass::Passthrough;
    }
    let is_close = inner.starts_with('/');
    let name = tag_name(tag);
    if !INLINE_TAGS.contains(&name.as_str()) || (!is_close && VOID_TAGS.contains(&name.as_str())) {
        return TagClass::Passthrough;
    }
    if is_close {
        TagClass::InlineClose
    } else {
        TagClass::InlineOpen
    }
}

/// A diffable unit of an HTML fragment: a run of content (`text`) tagged with the
/// stack of inline elements open around it (`context`). Folding inline tags into
/// context is what lets the diff notice a formatting-only change — the same word
/// under a different context is a different unit — and lets emission reconstruct a
/// balanced wrapper around any del/ins run.
///
/// `key` is the unit's rev-independent identity and is what the diff compares;
/// `text` is what emission writes out. They differ only for an asset URL, whose
/// `rev` query param names the side it was rendered for: the same unchanged image
/// renders as two different `<img>` tags across a Head/working-tree pair, and
/// comparing the raw tag marks it deleted-and-re-added (TRUNK-102). This is the
/// same rule anchor matching follows when it compares `Block.source` and never
/// `html`. Equality, hashing and ordering skip `text` for this reason — two units
/// that differ only by rev are the same unit.
#[derive(Debug, Clone, Eq)]
struct Unit {
    context: Vec<String>,
    text: String,
    key: String,
}

impl Unit {
    fn new(context: Vec<String>, text: String) -> Self {
        let key = strip_asset_rev(&text);
        Self { context, text, key }
    }

    /// The fields that define identity, in the order `Ord` compares them.
    fn identity(&self) -> (&[String], &str) {
        (&self.context, &self.key)
    }
}

impl PartialEq for Unit {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}

impl std::hash::Hash for Unit {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.identity().hash(state);
    }
}

impl PartialOrd for Unit {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Unit {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.identity().cmp(&other.identity())
    }
}

/// Blank the `rev` value, and the directory half of the `path` value, of every
/// `trunk-asset://` URL in a fragment, so the two sides of a diff compare an
/// image by what it points at rather than by which revision rendered it or
/// which directory the document sat in.
///
/// The directory goes because a renamed file resolves its relative images
/// against the path it had at each rev (TRUNK-162), so a document moved between
/// directories renders one untouched image as two different URLs. Only the
/// segments before the last `%2F` are dropped: two genuinely different images
/// still differ by their file name, which is the invariant
/// `strip_asset_rev_blanks_only_the_rev_and_leaves_other_text` pins.
///
/// The match is anchored on the whole prefix `build_image_rewrite` emits, up to
/// and including `rev=`, because `rev=` on its own is ordinary prose in a Git
/// tool's documentation (`--rev=main`, `prev=`). Matching it loose made a real
/// edit compare equal and put an unmarked row on screen — the defect class the
/// asset rewrite itself was working around.
fn strip_asset_rev(text: &str) -> String {
    const SCHEME: &str = "trunk-asset://asset/?repo=";
    /// Where a URL stops: the attribute quote, the tag end, or whitespace. A
    /// query param separator does not end the URL, only the value before it.
    fn url_end(s: &str) -> usize {
        s.find(|c: char| c == '"' || c == '\'' || c == '>' || c.is_whitespace())
            .unwrap_or(s.len())
    }

    /// Rewrite one param's value in place, keeping the tail `keep` returns.
    /// `&` is `&amp;` once the URL is an HTML attribute, so accept both.
    fn rewrite_param(url: &str, name: &str, keep: impl Fn(&str) -> usize) -> Option<String> {
        for sep in [format!("&amp;{name}="), format!("&{name}=")] {
            let Some(at) = url.find(&sep) else {
                continue;
            };
            let value_at = at + sep.len();
            let value_len = url[value_at..].find('&').unwrap_or(url.len() - value_at);
            let value = &url[value_at..value_at + value_len];

            return Some(format!(
                "{}{}{}",
                &url[..value_at],
                &value[keep(value)..],
                &url[value_at + value_len..]
            ));
        }
        None
    }

    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(SCHEME) {
        out.push_str(&rest[..at]);
        let url = &rest[at..at + url_end(&rest[at..])];
        rest = &rest[at + url.len()..];

        let blanked = rewrite_param(url, "rev", str::len);
        let url = blanked.as_deref().unwrap_or(url);
        // The path's directory is everything up to the last encoded separator.
        let named = rewrite_param(url, "path", |value| {
            value.rfind("%2F").map_or(0, |slash| slash + "%2F".len())
        });

        out.push_str(named.as_deref().unwrap_or(url));
    }
    out.push_str(rest);
    out
}

/// Fold a token stream into content units, resolving inline tags into each unit's
/// open-element context. `None` if the fragment's inline tags don't nest (a close
/// with no matching open, or an unclosed open) — a malformed fragment the merge
/// refuses rather than trying to balance.
fn build_units(tokens: &[Token]) -> Option<Vec<Unit>> {
    let mut stack: Vec<String> = Vec::new();
    let mut units = Vec::new();
    for token in tokens {
        match token {
            Token::Word(text) | Token::Space(text) => {
                units.push(Unit::new(stack.clone(), text.clone()));
            }
            Token::Tag(tag) => match classify_tag(tag) {
                TagClass::InlineOpen => stack.push(tag.clone()),
                TagClass::InlineClose => match stack.last() {
                    Some(top) if tag_name(top) == tag_name(tag) => {
                        stack.pop();
                    }
                    _ => return None,
                },
                TagClass::Passthrough => units.push(Unit::new(stack.clone(), tag.clone())),
            },
        }
    }
    stack.is_empty().then_some(units)
}

/// Open/close inline tags in `current` so it matches `target`, appending the tags
/// to `out`. Shared prefix stays; the divergent tail is closed (deepest first) then
/// the target's tail is opened.
fn transition(out: &mut String, current: &mut Vec<String>, target: &[String]) {
    let common = current
        .iter()
        .zip(target.iter())
        .take_while(|(a, b)| a == b)
        .count();
    while current.len() > common {
        let tag = current.pop().expect("len > common ≥ 0");
        let _ = write!(out, "</{}>", tag_name(&tag));
    }
    for tag in &target[common..] {
        out.push_str(tag);
        current.push(tag.clone());
    }
}

/// Emit one del/ins run: close every open inline element first (so the wrapper can
/// never straddle an element boundary), then wrap the run — reconstructing each
/// unit's own context inside the wrapper so a struck `<code>`/`<strong>` keeps its
/// tags and the fragment stays balanced.
/// A changed run of nothing but whitespace is reflow, not content. Marking it
/// paints a blank sliver on the screen; the caller emits it unmarked instead.
fn run_is_whitespace(units: &[Unit]) -> bool {
    units.iter().all(|u| u.text.trim().is_empty())
}

/// Returns whether it wrote a mark. A run of pure whitespace passes through
/// unwrapped, so it marks nothing; callers use this to tell a merge that showed
/// the reader a change from one that silently showed the same words again.
/// Asking the output string whether it contains the class name cannot answer
/// that: a document is free to contain `md-word-delete` as literal prose.
fn emit_run(
    out: &mut String,
    open: &mut Vec<String>,
    units: &[Unit],
    tag: &str,
    class: &str,
) -> bool {
    if run_is_whitespace(units) {
        for unit in units {
            transition(out, open, &unit.context);
            out.push_str(&unit.text);
        }
        return false;
    }

    transition(out, open, &[]);
    let _ = write!(out, "<{tag} class=\"{class}\">");
    let mut local: Vec<String> = Vec::new();
    for unit in units {
        transition(out, &mut local, &unit.context);
        out.push_str(&unit.text);
    }
    transition(out, &mut local, &[]);
    let _ = write!(out, "</{tag}>");
    true
}

/// The unit diff regrouped for emission. A `Changed` run carries every unit of
/// a contiguous rewritten region, both sides, including the whitespace-only
/// equal runs between its change ops: the spaces between rewritten words
/// survive an edit, and diffing past them one op at a time shattered one
/// rewrite into single-word del/ins pairs jammed back to back.
enum MergeRun {
    Equal {
        old_index: usize,
        new_index: usize,
        len: usize,
    },
    Changed {
        before: Vec<Unit>,
        after: Vec<Unit>,
    },
}

/// Regroup the unit diff's ops into `MergeRun`s, coalescing change ops across
/// the whitespace-only equal runs that separate them. An equal run bridges
/// only when a change op follows it; a trailing space after the last change
/// stays equal.
fn coalesce_runs(ops: &[similar::DiffOp], before: &[Unit], after: &[Unit]) -> Vec<MergeRun> {
    let mut runs: Vec<MergeRun> = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let old = op.old_range();
        let new = op.new_range();
        if !matches!(op, similar::DiffOp::Equal { .. }) {
            push_changed(&mut runs, &before[old], &after[new]);
            continue;
        }

        let bridges = matches!(runs.last(), Some(MergeRun::Changed { .. }))
            && ops
                .get(i + 1)
                .is_some_and(|next| !matches!(next, similar::DiffOp::Equal { .. }))
            && run_is_whitespace(&after[new.clone()]);
        if bridges {
            push_changed(&mut runs, &before[old], &after[new]);
        } else {
            runs.push(MergeRun::Equal {
                old_index: old.start,
                new_index: new.start,
                len: new.len(),
            });
        }
    }
    runs
}

fn push_changed(runs: &mut Vec<MergeRun>, before: &[Unit], after: &[Unit]) {
    match runs.last_mut() {
        Some(MergeRun::Changed {
            before: del,
            after: ins,
        }) => {
            del.extend_from_slice(before);
            ins.extend_from_slice(after);
        }
        _ => runs.push(MergeRun::Changed {
            before: before.to_vec(),
            after: after.to_vec(),
        }),
    }
}

/// Whether `units` leaves emission inside a `<pre>` block. `pre` is not an
/// inline element, so its tags ride through as passthrough content units and
/// the open-context stack never sees them.
fn track_preformatted(units: &[Unit], preformatted: &mut bool) {
    for unit in units {
        if unit.text.starts_with('<') && tag_name(&unit.text) == "pre" {
            *preformatted = !unit.text.starts_with("</");
        }
    }
}

/// Walk the regrouped diff into one merged fragment: `Equal` runs pass through
/// (adjusting the open-context), each `Changed` run becomes one balanced
/// `md-word-delete` wrapper and one `md-word-add` wrapper, separated by a
/// space so struck text never renders jammed against inserted text. Inside
/// `<pre>` no space is fabricated: whitespace is preserved there, and the
/// separator would corrupt the displayed code.
/// The flag reports whether any mark was written, so a caller can refuse a merge
/// that shows the reader nothing without having to search the output for a class
/// name the document itself might contain.
fn merge_emit(runs: &[MergeRun], after: &[Unit]) -> (String, bool) {
    let mut out = String::new();
    let mut open: Vec<String> = Vec::new();
    let mut preformatted = false;
    let mut marked = false;
    for run in runs {
        match run {
            MergeRun::Equal { new_index, len, .. } => {
                let units = &after[*new_index..new_index + len];
                for unit in units {
                    transition(&mut out, &mut open, &unit.context);
                    out.push_str(&unit.text);
                }
                track_preformatted(units, &mut preformatted);
            }
            MergeRun::Changed { before, after } => {
                marked |= emit_run(&mut out, &mut open, before, "del", "md-word-delete");
                track_preformatted(before, &mut preformatted);
                if !preformatted && !run_is_whitespace(before) && !run_is_whitespace(after) {
                    out.push(' ');
                }
                marked |= emit_run(&mut out, &mut open, after, "ins", "md-word-add");
                track_preformatted(after, &mut preformatted);
            }
        }
    }
    transition(&mut out, &mut open, &[]);
    (out, marked)
}

/// Self-check that the merged fragment's tags nest correctly. The merge returns
/// `None` rather than hand a caller broken markup — losing a real change to the
/// block-level fallback beats emitting an unbalanced fragment.
fn merged_is_balanced(html: &str) -> bool {
    let mut stack: Vec<String> = Vec::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        rest = &rest[open..];
        let Some(close) = rest.find('>') else {
            return false;
        };
        let tag = &rest[..=close];
        rest = &rest[close + 1..];
        match classify_tag(tag) {
            TagClass::InlineOpen => stack.push(tag_name(tag)),
            TagClass::InlineClose => match stack.pop() {
                Some(name) if name == tag_name(tag) => {}
                _ => return false,
            },
            TagClass::Passthrough => {}
        }
    }
    stack.is_empty()
}

/// Fraction of *word* tokens that must change before the merge gives up and falls
/// back — the "confetti" fence. Measured on words only (not tags/whitespace) so a
/// formatting-only move (e.g. un-bolding a word) leaves every word Equal and stays
/// cheap, while a genuine rewrite pushes it over the threshold.
///
/// A fraction rather than a float so the comparison is exact integer
/// arithmetic: the counters it weighs are word counts.
const MAX_CHANGED_SHARE: (usize, usize) = (1, 2);

/// Count the `Word` tokens in a slice. Density is measured on words only: the
/// always-shared structural tokens (`<p>`/`</p>` tags, aligned whitespace) would
/// otherwise dilute the ratio so far that no all-word rewrite could ever cross the
/// threshold at the block level (a `<p>`-wrapped fragment is ~half tags+spaces).
fn word_count(tokens: &[Token]) -> usize {
    tokens
        .iter()
        .filter(|t| matches!(t, Token::Word(_)))
        .count()
}

/// Whether more than `MAX_CHANGED_SHARE` of the word tokens change — the signal
/// that this is a rewrite, not an edit, and a word-level diff would be noise
/// (grill §"Sharpened the guards"): the dedicated density fence.
fn too_dense(before: &[Token], after: &[Token]) -> bool {
    let total = word_count(before) + word_count(after);
    if total == 0 {
        return false;
    }
    let mut changed = 0usize;
    for op in similar::capture_diff_slices(similar::Algorithm::Myers, before, after) {
        match op {
            similar::DiffOp::Equal { .. } => {}
            similar::DiffOp::Delete {
                old_index, old_len, ..
            } => changed += word_count(&before[old_index..old_index + old_len]),
            similar::DiffOp::Insert {
                new_index, new_len, ..
            } => changed += word_count(&after[new_index..new_index + new_len]),
            similar::DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                changed += word_count(&before[old_index..old_index + old_len]);
                changed += word_count(&after[new_index..new_index + new_len]);
            }
        }
    }
    // changed / total > num / den, cross-multiplied so nothing rounds.
    let (num, den) = MAX_CHANGED_SHARE;
    changed * den > total * num
}

/// Merge the raw (unsanitized) before/after HTML of one changed leaf block into a
/// single word-level diff fragment: removed words wrapped in
/// `<del class="md-word-delete">`, added in `<ins class="md-word-add">`, tags kept
/// balanced. `None` when a guard trips (input imbalance, an unbalanced result, or
/// a merge that marked nothing) — the caller then falls back to the shipped
/// block-level `Removed`+`Added` pair.
/// The output is `UNsanitized`; `changed_fragments` sanitizes it before it crosses IPC.
fn html_token_merge(before_raw: &str, after_raw: &str) -> Option<String> {
    let (_, after_units, runs) = merge_units(before_raw, after_raw)?;
    let (merged, marked) = merge_emit(&runs, &after_units);
    if !marked {
        // Nothing visible changed between the two renders, so a single merged
        // copy would state a change it cannot show. The before/after pair at
        // least gives the reader two copies to compare. `leaf_word_merge`
        // refuses the same shape for the same reason.
        return None;
    }
    merged_is_balanced(&merged).then_some(merged)
}

/// The guarded front half every word merge shares: size, token, and density
/// fences, then units, their diff, and the coalesced runs. `None` means the
/// pair is not merge material and the caller falls back to its block- or
/// leaf-level rendering.
type MergeUnits = (Vec<Unit>, Vec<Unit>, Vec<MergeRun>);
fn merge_units(before_raw: &str, after_raw: &str) -> Option<MergeUnits> {
    if before_raw.len() > MAX_MERGE_BYTES || after_raw.len() > MAX_MERGE_BYTES {
        return None;
    }
    let before_tokens = tokenize(before_raw);
    let after_tokens = tokenize(after_raw);
    if before_tokens.len() > MAX_MERGE_TOKENS || after_tokens.len() > MAX_MERGE_TOKENS {
        return None;
    }
    if too_dense(&before_tokens, &after_tokens) {
        return None;
    }
    let before_units = build_units(&before_tokens)?;
    let after_units = build_units(&after_tokens)?;
    let ops = similar::capture_diff_slices(similar::Algorithm::Myers, &before_units, &after_units);
    let runs = coalesce_runs(&ops, &before_units, &after_units);
    Some((before_units, after_units, runs))
}

/// Which copy of a `Changed` row a side-specific merge feeds.
#[derive(Clone, Copy, PartialEq)]
enum MergeSide {
    Before,
    After,
}

/// One copy's view of the word merge: `Equal` runs pass through from this
/// side's units, this side's changed runs are marked (`del` on the before
/// copy, `ins` on the after), and the other side's runs are omitted — the
/// before copy shows what left, the after copy what arrived.
fn merge_emit_one_side(
    runs: &[MergeRun],
    before: &[Unit],
    after: &[Unit],
    side: MergeSide,
) -> (String, bool) {
    let mut out = String::new();
    let mut open: Vec<String> = Vec::new();
    let mut marked = false;
    for run in runs {
        match run {
            MergeRun::Equal {
                old_index,
                new_index,
                len,
            } => {
                let units = match side {
                    MergeSide::Before => &before[*old_index..old_index + len],
                    MergeSide::After => &after[*new_index..new_index + len],
                };
                for unit in units {
                    transition(&mut out, &mut open, &unit.context);
                    out.push_str(&unit.text);
                }
            }
            MergeRun::Changed { before, after } => {
                marked |= match side {
                    MergeSide::Before => {
                        emit_run(&mut out, &mut open, before, "del", "md-word-delete")
                    }
                    MergeSide::After => emit_run(&mut out, &mut open, after, "ins", "md-word-add"),
                };
            }
        }
    }
    transition(&mut out, &mut open, &[]);
    (out, marked)
}

/// Word-merge one pair of container leaves into the two side-specific marked
/// fragments, both balance-checked. `None` sends the pair back to the
/// whole-leaf tint.
fn leaf_word_merge(before_raw: &str, after_raw: &str) -> Option<(String, String)> {
    let (before_units, after_units, runs) = merge_units(before_raw, after_raw)?;
    let (before_marked, before_has_mark) =
        merge_emit_one_side(&runs, &before_units, &after_units, MergeSide::Before);
    let (after_marked, after_has_mark) =
        merge_emit_one_side(&runs, &before_units, &after_units, MergeSide::After);
    if !before_has_mark && !after_has_mark {
        // Nothing visible changed between the renders (a markup-only edit the
        // renderer omits); unmarked copies would hide the change entirely,
        // the tint at least says where it is.
        return None;
    }
    (merged_is_balanced(&before_marked) && merged_is_balanced(&after_marked))
        .then_some((before_marked, after_marked))
}

/// comrak's standalone render of a table row carries the section tag the row
/// would open or close in its table — `<thead>…</thead>` around a header
/// row, an unclosed `<tbody>` before the first body row. The leaf itself is
/// the `<tr>`; the section belongs to the container and would nest or dangle
/// if spliced.
fn strip_table_section(raw: &str) -> &str {
    let mut rest = raw.trim();
    for prefix in ["<thead>", "<tbody>"] {
        rest = rest.strip_prefix(prefix).unwrap_or(rest).trim_start();
    }
    for suffix in ["</thead>", "</tbody>"] {
        rest = rest.strip_suffix(suffix).unwrap_or(rest).trim_end();
    }
    rest
}

/// Replace one leaf's whole element in a sourcepos-annotated container
/// fragment, matched by its unique `data-sourcepos` and closed by scanning
/// same-tag nesting (a list item can hold a nested list of more items).
/// `None` when the element cannot be located; the caller falls back to the
/// tint, which degrades gracefully rather than corrupt the fragment.
fn replace_leaf(
    sourcepos_html: &str,
    tag: &str,
    sourcepos: &str,
    replacement: &str,
) -> Option<String> {
    let (start, end) = element_span(sourcepos_html, tag, sourcepos)?;
    if !replacement.trim_start().starts_with(&format!("<{tag}")) {
        // The standalone render wraps some leaves differently than they sit
        // in the container (a header row gains its own <thead>); splicing
        // that in would nest sections.
        return None;
    }

    let mut out = String::with_capacity(sourcepos_html.len() + replacement.len());
    out.push_str(&sourcepos_html[..start]);
    out.push_str(replacement);
    out.push_str(&sourcepos_html[end..]);
    Some(out)
}

/// The byte span of one leaf's whole element in a sourcepos-annotated fragment,
/// matched by its tag AND `data-sourcepos` together, and closed by scanning
/// same-tag nesting (a list item can hold a nested list of more items).
///
/// Sourcepos alone does not identify the element: a one-item list gives the
/// `<ul>` and its only `<li>` the same value, and matching the first of them
/// operated on the container (TRUNK-112).
fn element_span(sourcepos_html: &str, tag: &str, sourcepos: &str) -> Option<(usize, usize)> {
    if tag.is_empty() {
        return None;
    }
    let start = sourcepos_html.find(&format!("<{tag} data-sourcepos=\"{sourcepos}\""))?;

    let open_marker = format!("<{tag}");
    let close_marker = format!("</{tag}>");
    let mut depth = 1usize;
    let mut pos = start + open_marker.len();
    while depth > 0 {
        let rest = &sourcepos_html[pos..];
        let next_open = rest.find(&open_marker).map(|i| {
            let after = rest[i + open_marker.len()..].chars().next();
            (i, matches!(after, Some(' ' | '>' | '/')))
        });
        let next_close = rest.find(&close_marker)?;
        match next_open {
            Some((i, true)) if i < next_close => {
                depth += 1;
                pos += i + open_marker.len();
            }
            Some((i, false)) if i < next_close => {
                pos += i + open_marker.len();
            }
            _ => {
                depth -= 1;
                pos += next_close + close_marker.len();
            }
        }
    }

    Some((start, pos))
}

/// The before/after fragments for a `Changed` row, plus the optional merged copy.
/// `before_html`/`after_html` feed the split columns. `merged_html` is the single
/// copy the inline view renders: for a single-leaf block (paragraph, heading) it
/// is the GitHub-style inline del/ins token merge, and for a container it is the
/// after skeleton with removed leaves spliced back in. `None` for `code_block`
/// (never token-merge highlighted `<pre>`, invariant §4), for rewrites the
/// density/balance guards reject, and on any structural failure — the inline view
/// then falls back to the before/after pair.
struct ChangedFragments {
    before_html: String,
    after_html: String,
    merged_html: Option<String>,
    /// The folded copies for hunk mode — the merged copy for inline, the two
    /// tinted column fragments for split, each with a `rendered-fold-note`
    /// marker element spliced in at every gap a fold left. `None` for
    /// single-leaf blocks and containers with nothing to fold.
    hunk_merged_html: Option<String>,
    hunk_before_html: Option<String>,
    hunk_after_html: Option<String>,
    has_tints: bool,
    renders_identically: bool,
}

fn changed_fragments(
    before: &Block,
    after: &Block,
    dirty: &DirtyLines<'_>,
    context_lines: u32,
) -> ChangedFragments {
    if before.leaves.is_empty() || after.leaves.is_empty() {
        return single_leaf_fragments(before, after);
    }

    let before_sigs: Vec<String> = before.leaves.iter().map(|l| l.signature.clone()).collect();
    let after_sigs: Vec<String> = after.leaves.iter().map(|l| l.signature.clone()).collect();
    let ops = similar::capture_diff_slices(similar::Algorithm::Myers, &before_sigs, &after_sigs);

    let LeafMarks {
        before_tints,
        after_tints,
        before_frag,
        after_frag,
        word_marked,
    } = mark_leaves(before, after, &ops);

    let merged_raw = merged_container_raw(before, after, &ops);
    // The fold runs per side, each against its own keep set: the split columns
    // are the two tinted fragments, the inline view is the merged copy (which
    // lives on the AFTER skeleton, so it folds by the after side's set).
    let keep_after = leaves_to_keep(
        &ops,
        &before.leaves,
        &after.leaves,
        Side::After,
        dirty,
        context_lines,
    );
    let keep_before = leaves_to_keep(
        &ops,
        &before.leaves,
        &after.leaves,
        Side::Before,
        dirty,
        context_lines,
    );
    let folded_merged = merged_raw
        .as_deref()
        .zip(keep_after.as_deref())
        .and_then(|(m, keep)| drop_leaves(m, &after.leaves, keep));
    let folded_before = keep_before.as_deref().and_then(|keep| {
        drop_leaves(
            &tint_leaves(&before_frag, &before_tints),
            &before.leaves,
            keep,
        )
    });
    let folded_after = keep_after
        .as_deref()
        .and_then(|keep| drop_leaves(&tint_leaves(&after_frag, &after_tints), &after.leaves, keep));
    let before_html = sanitize_html(&tint_leaves(&before_frag, &before_tints));
    let after_html = sanitize_html(&tint_leaves(&after_frag, &after_tints));
    ChangedFragments {
        // Read off the SHIPPED fragments, never off the tint list: a tint that
        // was pushed but never landed (an element the lookup could not find, or
        // a class sanitize stripped) would otherwise have the row claim a mark
        // it does not carry. The frontend drops the block wash on this flag and
        // `illegible_rows` trusts it, so a false claim leaves the reader nothing
        // and the gate blind to it — which is how TRUNK-112 hid.
        has_tints: tinted(&before_html) || tinted(&after_html) || word_marked,
        before_html,
        after_html,
        merged_html: merged_raw.as_deref().map(sanitize_html),
        hunk_merged_html: folded_merged.as_ref().map(|(f, _)| sanitize_html(f)),
        hunk_before_html: folded_before.as_ref().map(|(f, _)| sanitize_html(f)),
        hunk_after_html: folded_after.as_ref().map(|(f, _)| sanitize_html(f)),
        renders_identically: renders_same(&before.html, &after.html),
    }
}

/// The row a block with no inner structure on one side renders as.
///
/// BOTH sides must be leaf-bearing to diff by leaf. A blockquote lends its
/// leaves from the single container it wraps, so leaf-bearing-ness follows
/// content, not kind, and one row's two sides can disagree: a quoted list that
/// gains a paragraph is a container before and not after. The container path
/// reads each side's `sourcepos_html`, which a non-container leaves empty, and
/// the reader lost that whole side of the diff.
fn single_leaf_fragments(before: &Block, after: &Block) -> ChangedFragments {
    // A fenced code block never reaches the token merge (invariant §4), for the
    // inline copy or for the columns: a mark splices the highlighted `<code>`
    // into three siblings around it. Kind alone misses a fence inside a
    // blockquote, whose kind is the quote, so the fragments are asked directly.
    let holds_a_fence = |b: &Block| b.kind == "code_block" || b.raw_html.contains("<pre>");
    let can_merge = !holds_a_fence(before) && !holds_a_fence(after);

    let merged_html = can_merge
        .then(|| html_token_merge(&before.raw_html, &after.raw_html))
        .flatten()
        .map(|m| sanitize_html(&m));

    // A reflow renders the same words on both sides, but its moved line break
    // still pairs as a changed run carrying a word, and the columns would mark
    // a word the reader can see did not change. The plain renders and the wash
    // stay, and the row's identical-render declaration explains it.
    let renders_identically = renders_same(&before.html, &after.html);

    // One row's two sides can disagree about being leaf-bearing (a quoted list
    // that becomes a quoted image), and a leaf-bearing side carries no
    // `raw_html`. Merging an empty fragment emits an EMPTY column, which is the
    // whole of that side missing from the split view. The density fence does not
    // catch it: with no word on either side it has nothing to weigh.
    let both_sides_have_a_fragment = !before.raw_html.is_empty() && !after.raw_html.is_empty();

    // The split columns carry the same word marks the inline copy does, each
    // side showing only its own. Without them a one-clause edit reached the
    // reader as two whole paragraphs washed red and green, and finding the
    // clause meant reading both. Every guard the merge applies (density,
    // balance, a merge that marks nothing) drops the pair back to the plain
    // renders, and the wash with it.
    let (before_html, after_html) =
        (can_merge && both_sides_have_a_fragment && !renders_identically)
            .then(|| leaf_word_merge(&before.raw_html, &after.raw_html))
            .flatten()
            .map(|(b, a)| (sanitize_html(&b), sanitize_html(&a)))
            .filter(|(b, a)| marks_point_at_words(b, a))
            .unwrap_or_else(|| (before.html.clone(), after.html.clone()));

    ChangedFragments {
        // Read off the SHIPPED fragments for the reason `changed_fragments`
        // states. A mark the merge claims but sanitize stripped would have the
        // row drop its wash and show the reader nothing.
        has_tints: has_word_mark(&before_html) || has_word_mark(&after_html),
        before_html,
        after_html,
        merged_html,
        // A single-leaf block is one unit of prose: there is no inner structure
        // to fold, so hunk mode renders the same copies.
        hunk_merged_html: None,
        hunk_before_html: None,
        hunk_after_html: None,
        renders_identically,
    }
}

/// Each side's fragment and the tints its leaves earned from one leaf diff.
struct LeafMarks<'a> {
    before_tints: Vec<(&'a str, &'a str, &'a str)>,
    after_tints: Vec<(&'a str, &'a str, &'a str)>,
    before_frag: String,
    after_frag: String,
    word_marked: bool,
}

/// Walk the leaf diff, tinting whole leaves and word-merging the pairs that take it.
///
/// `word_marked` records that at least one pair was spliced in place, which the
/// fragments themselves cannot report: a word-level mark is not a leaf tint.
fn mark_leaves<'a>(before: &'a Block, after: &'a Block, ops: &[similar::DiffOp]) -> LeafMarks<'a> {
    let mut marks = LeafMarks {
        before_tints: Vec::new(),
        after_tints: Vec::new(),
        before_frag: before.sourcepos_html.clone(),
        after_frag: after.sourcepos_html.clone(),
        word_marked: false,
    };

    for op in ops.iter().copied() {
        match op {
            similar::DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for k in 0..len {
                    let b = &before.leaves[old_index + k];
                    let a = &after.leaves[new_index + k];
                    if markup_only_change(b, a) {
                        marks
                            .before_tints
                            .push((&b.tag, &b.sourcepos, "md-removed"));
                        marks.after_tints.push((&a.tag, &a.sourcepos, "md-added"));
                    }
                }
            }
            similar::DiffOp::Delete {
                old_index, old_len, ..
            } => {
                for l in &before.leaves[old_index..old_index + old_len] {
                    marks
                        .before_tints
                        .push((&l.tag, &l.sourcepos, "md-removed"));
                }
            }
            similar::DiffOp::Insert {
                new_index, new_len, ..
            } => {
                for l in &after.leaves[new_index..new_index + new_len] {
                    marks.after_tints.push((&l.tag, &l.sourcepos, "md-added"));
                }
            }
            similar::DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                // Positional pairs word-merge like a paragraph does; a pair the
                // guards refuse, the uneven tail, and a pair whose element the
                // splice cannot find keep the whole-leaf wash.
                for k in 0..old_len.max(new_len) {
                    let b = (k < old_len).then(|| &before.leaves[old_index + k]);
                    let a = (k < new_len).then(|| &after.leaves[new_index + k]);
                    let swapped = match (b, a) {
                        (Some(b), Some(a)) => {
                            try_leaf_swap(b, a, &mut marks.before_frag, &mut marks.after_frag)
                        }
                        _ => false,
                    };
                    if swapped {
                        marks.word_marked = true;
                        continue;
                    }
                    if let Some(b) = b {
                        marks
                            .before_tints
                            .push((&b.tag, &b.sourcepos, "md-removed"));
                    }
                    if let Some(a) = a {
                        marks.after_tints.push((&a.tag, &a.sourcepos, "md-added"));
                    }
                }
            }
        }
    }

    marks
}

/// Whether a shipped fragment actually carries a leaf tint.
fn tinted(html: &str) -> bool {
    MD_TINT_CLASSES
        .iter()
        .any(|c| html.contains(&format!("class=\"{c}\"")))
}

/// Whether a shipped fragment actually carries a word mark. Keyed on the whole
/// opening tag the emission writes, never the bare class name: a document is
/// free to contain `md-word-delete` as prose.
fn has_word_mark(html: &str) -> bool {
    MD_WORD_CLASSES
        .iter()
        .any(|c| html.contains(&format!("class=\"{c}\">")))
}

/// Stands for an image in the scan below. An `<img>` is content the reader
/// sees, so a mark wrapping one points at something even with no text inside
/// it, and a fragment whose only content is one is not blank.
const IMAGE_TOKEN: &str = " \u{fffc} ";

/// A fragment's visible content, split into what a word mark wraps and what it
/// does not, counted in words with each image as one. An author's own `<del>`
/// may sit inside a mark run, so the scan counts `del`/`ins` nesting rather
/// than stopping at the first close.
fn words_in_and_out_of_marks(html: &str) -> (Vec<String>, Vec<String>) {
    let (mut inside, mut outside) = (String::new(), String::new());
    let mut depth = 0usize;
    let mut rest = html;

    while let Some(open) = rest.find('<') {
        if depth > 0 {
            inside.push_str(&rest[..open]);
        } else {
            outside.push_str(&rest[..open]);
        }
        rest = &rest[open..];
        let Some(close) = rest.find('>') else {
            break;
        };
        let tag = &rest[..=close];
        rest = &rest[close + 1..];

        let name = tag_name(tag);
        if name == "img" {
            if depth > 0 {
                inside.push_str(IMAGE_TOKEN);
            } else {
                outside.push_str(IMAGE_TOKEN);
            }
            continue;
        }
        if !matches!(name.as_str(), "del" | "ins") {
            continue;
        }
        if tag.starts_with("</") {
            depth = depth.saturating_sub(1);
        } else if depth > 0 || MD_WORD_CLASSES.iter().any(|c| tag.contains(c)) {
            depth += 1;
        }
    }
    if depth > 0 {
        inside.push_str(rest);
    } else {
        outside.push_str(rest);
    }

    (words_of(&inside), words_of(&outside))
}

fn words_of(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

/// Whether a marked pair shows the reader what changed, asked of the shipped
/// fragments rather than of the merge's report. Both halves have been observed
/// failing. A mark can wrap content the sanitizer removed, a raw-HTML
/// placeholder among them, and then paint nothing at all. And a mark can
/// swallow the whole block, which is what a heading whose level changed does:
/// its `<h2>` tags pair as a changed run and the strike-through runs over every
/// word. Either way the plain renders and the block wash say more, so the pair
/// goes back.
fn marks_point_at_words(before: &str, after: &str) -> bool {
    let (before_marked, before_plain) = words_in_and_out_of_marks(before);
    let (after_marked, after_plain) = words_in_and_out_of_marks(after);

    let marks_a_word = !before_marked.is_empty() || !after_marked.is_empty();
    let leaves_text_to_read_it_against = !before_plain.is_empty() && !after_plain.is_empty();

    marks_a_word && leaves_text_to_read_it_against
}

/// Whether a rendered fragment puts nothing at all in front of the reader.
///
/// The rendered view's recurring question, asked at every point where a block
/// could reach the screen blank: the oracle's two arms, the identical-render
/// claim, the fold, and the source fallback in `extract_blocks`.
///
/// Text is not the only thing a reader sees. An image, a horizontal rule and a
/// checkbox render from their markup alone and carry no text at all, so a
/// fragment holding one is showing something even when `visible` comes back
/// empty.
fn shows_nothing(html: &str) -> bool {
    visible(html).is_empty() && !holds_visual_content(html)
}

/// The void elements that draw something on their own, with no text between
/// tags. `<input>` is here for a task-list checkbox, the one form control
/// `sanitize_html` allows through.
const VISUAL_TAGS: &[&str] = &["<img", "<hr", "<input"];

/// Whether a fragment renders an element the reader can see without text.
fn holds_visual_content(html: &str) -> bool {
    VISUAL_TAGS.iter().any(|tag| html.contains(tag))
}

/// Whether two rendered fragments show the same visible text. Compares the
/// text with tags stripped and whitespace runs collapsed: a rewrap changes
/// where the line breaks fall inside the html, and HTML collapses those to one
/// space when it displays them, so the reader sees no difference at all.
///
/// Deliberately text-only. A markup-only edit — unbolding a phrase, changing a
/// link target — keeps the same text but renders visibly differently, and must
/// not be called identical: the reader needs its wash to find it.
/// Every changed row the reader cannot recognize as changed, as
/// `(row index, what is wrong)`. Empty means the diff is legible.
///
/// This is the rendered view's acceptance criterion, written as a check. The
/// feature is judged by what a reader sees, and a suite that asserts on fields
/// and HTML fragments can only confirm what its author already expected; it
/// cannot report a block that arrived on screen saying nothing. Every defect
/// this feature has shipped to a reader has been a violation of one of the two
/// rules below.
///
/// **Legibility.** A changed row must carry at least one of: a word mark, a
/// leaf tint, a `renders_identically` declaration, or a before/after pair
/// whose two sides visibly differ. The pair is itself a signal — the reader
/// sees two copies and compares them — which is why a code block or a dense
/// rewrite is legible with no marks at all.
///
/// **Folds keep the change.** A folded copy never empties a block that had
/// content. Hiding unchanged leaves is the point; hiding all of them means the
/// fold could not tell which leaf changed, and the reader is left with an
/// empty container.
///
/// Test-gated: this is the suite's oracle, not a runtime check. The pipeline
/// must satisfy it, never consult it.
#[cfg(test)]
fn illegible_rows(rows: &[DiffRow]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let DiffRow::Changed {
            before_html,
            after_html,
            merged_html,
            hunk_merged_html,
            has_tints,
            renders_identically,
            ..
        } = row
        else {
            continue;
        };

        // What the inline view actually puts on screen: the merged copy when
        // one exists, otherwise the before/after pair.
        let (shown, is_pair) = merged_html.as_ref().map_or_else(
            || (format!("{before_html}{after_html}"), true),
            |m| (m.clone(), false),
        );
        // Keyed on the whole opening tag the emission writes, never on the bare
        // class name: a document may contain `md-word-delete` as prose, and an
        // author's own `<del class="md-word-delete">` is sanitized to plain text
        // (a code span escapes its brackets), so only the merge can produce this.
        let marked = MD_WORD_CLASSES
            .iter()
            .any(|c| shown.contains(&format!("class=\"{c}\">")))
            || MD_TINT_CLASSES
                .iter()
                .any(|c| shown.contains(&format!("class=\"{c}\"")));
        // A blank side is not a difference the reader can read: it is the new
        // content missing from the screen. Comparing the two texts alone called
        // that "the sides visibly differ" and passed the row.
        let pair_differs = is_pair
            && visible(before_html) != visible(after_html)
            && !shows_nothing(before_html)
            && !shows_nothing(after_html);

        // An identical-render claim only means something when there IS text
        // that reads the same on both sides. With nothing visible on either,
        // the claim is vacuous and the row shows the reader nothing — the same
        // reasoning the `pair_differs` arm above already applies to a blank
        // side (TRUNK-132).
        let identical_and_visible = *renders_identically && !shows_nothing(after_html);

        // A column with no markup at all is that side of the row missing from
        // the split view, which has nothing else to show. `shows_nothing` is
        // text-only and an image-only block legitimately shows no text, so this
        // asks whether the fragment carries anything. It is reported instead of
        // the legibility arm below, never as well: one defect, one name.
        let empty_column = before_html.trim().is_empty() || after_html.trim().is_empty();
        if empty_column {
            out.push((i, "a split column is empty".to_string()));
        }

        if !empty_column && !marked && !has_tints && !identical_and_visible && !pair_differs {
            out.push((
                i,
                "changed, but carries no mark, no tint, no identical-render \
                 declaration, and no visibly differing before/after pair"
                    .to_string(),
            ));
        }

        // What the SPLIT view puts on screen is the pair, always. It has no
        // merged copy to fall back on. A row the merged copy marks while
        // neither column does sends that reader two washed blocks to compare
        // word by word, legible as changed and unreadable as a change, which is
        // how a whole class of paragraph edits reached the screen.
        //
        // Two rows are exempt. A reflow declares that no rendered word moved, so
        // a mark would point at something the reader cannot see. And a row whose
        // two columns share no word at all was replaced whole rather than
        // edited, so there is nothing inside it to point at and the wash is the
        // right signal.
        let after_words = visible(after_html);
        let columns_share_a_word = visible(before_html).iter().any(|w| after_words.contains(w));
        if !is_pair
            && marks(&shown) > 0
            && marks(before_html) == 0
            && marks(after_html) == 0
            && !renders_identically
            && columns_share_a_word
        {
            out.push((
                i,
                "the split columns carry no mark while the merged copy does".to_string(),
            ));
        }

        if let (Some(folded), Some(full)) = (hunk_merged_html, merged_html.as_ref())
            && shows_nothing(folded)
            && !shows_nothing(full)
        {
            out.push((i, "the fold emptied a block that had content".to_string()));
        }

        // Hiding unchanged leaves is the point of the fold; hiding a leaf the
        // unfolded copy marked is dropping the one thing the reader opened the
        // row to see. Hunk mode is the default view, so a fold that loses the
        // mark shows the reader exactly the unfixed defect. Counted, because a
        // fold legitimately drops the marks of leaves it hides entirely.
        if let (Some(folded), Some(full)) = (hunk_merged_html, merged_html.as_ref())
            && marks(full) > 0
            && marks(folded) == 0
        {
            out.push((
                i,
                "the fold hid every leaf the unfolded copy marked as changed".to_string(),
            ));
        }
    }
    out
}

/// How many change marks a fragment carries: leaf tints and word marks, keyed
/// on the whole opening tag for the reason `illegible_rows` is.
#[cfg(test)]
fn marks(html: &str) -> usize {
    MD_WORD_CLASSES
        .iter()
        .map(|c| html.matches(&format!("class=\"{c}\">")).count())
        .chain(
            MD_TINT_CLASSES
                .iter()
                .map(|c| html.matches(&format!("class=\"{c}\"")).count()),
        )
        .sum()
}

/// The words a fragment puts on screen: tags stripped, whitespace runs
/// collapsed the way HTML collapses them when it displays them. This is the
/// reader's view of a fragment, and every check about what the reader can see
/// is expressed over it.
fn visible(html: &str) -> Vec<String> {
    let html = strip_fold_notes(html);
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.split_whitespace().map(str::to_string).collect()
}

/// Remove every `drop_leaves` gap-note element (a `<li>` or a `<tr>` tagged
/// `FOLD_NOTE_CLASS`) whole, so its own text never counts as content a reader
/// can read — `visible()`'s only caller that sees such a note is a check over
/// `hunk_*_html`, and every one of them means "does this fragment show real
/// content", never "is this fragment nonempty".
fn strip_fold_notes(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    loop {
        let Some((tag, start)) = ["li", "tr"]
            .iter()
            .filter_map(|tag| {
                rest.find(&format!("<{tag} class=\"{FOLD_NOTE_CLASS}\""))
                    .map(|i| (*tag, i))
            })
            .min_by_key(|&(_, i)| i)
        else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..start]);
        let close = format!("</{tag}>");
        let Some(end) = rest[start..].find(&close) else {
            out.push_str(&rest[start..]);
            return out;
        };
        rest = &rest[start + end + close.len()..];
    }
}

fn renders_same(before_html: &str, after_html: &str) -> bool {
    // Tag structure must match too, or an unbold would read as identical.
    fn tags(html: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = html;
        while let Some(open) = rest.find('<') {
            rest = &rest[open..];
            let Some(close) = rest.find('>') else { break };
            out.push(rest[..=close].to_string());
            rest = &rest[close + 1..];
        }
        out
    }
    visible(before_html) == visible(after_html) && tags(before_html) == tags(after_html)
}

/// Whether two leaves the signature diff called `Equal` in fact render
/// differently — a markup-only edit: unbolding a phrase, retargeting a link,
/// an HTML comment. A leaf's signature is its visible TEXT, so such an edit
/// leaves every leaf `Equal` while the item genuinely changed, and nothing
/// downstream marks it (TRUNK-101, the third time this class shipped).
///
/// Asks what the READER sees, via `renders_same`, not whether the html
/// strings differ. Two reasons the strings differ without the render doing so:
/// a source reflow moves newlines inside the leaf, which HTML collapses when
/// it displays them; and an asset URL carries the rev of the side that
/// rendered it, so an untouched image differs across sides (TRUNK-102).
fn markup_only_change(before: &Leaf, after: &Leaf) -> bool {
    !renders_same(
        &strip_asset_rev(&before.raw_html),
        &strip_asset_rev(&after.raw_html),
    )
}

/// The suggestion-mode copy of a changed container: the after skeleton with
/// deleted leaves spliced back in tinted red, inserted leaves tinted green,
/// and cleanly pairing leaves replaced by their del+ins word merge. `None` on
/// any structural failure; the merged view then falls back to the
/// before/after pair.
///
/// The merged fragment before sanitization, where every leaf the merge left
/// alone still carries its `data-sourcepos`. Callers sanitize what they ship;
/// the hunk fold needs those attributes to find and drop unchanged leaves, and
/// sanitization strips them.
fn merged_container_raw(before: &Block, after: &Block, ops: &[similar::DiffOp]) -> Option<String> {
    let mut frag = after.sourcepos_html.clone();
    let mut tints: Vec<(&str, &str, &str)> = Vec::new();

    // Removed leaves splice in first, while every anchor's element is still
    // pristine — a Replace splice strips its leaf's sourcepos, and a tail
    // deletion anchored on that leaf would otherwise lose the whole copy.
    for op in ops.iter().copied() {
        match op {
            similar::DiffOp::Delete {
                old_index,
                old_len,
                new_index,
            } => {
                insert_removed_leaves(
                    &mut frag,
                    &before.leaves[old_index..old_index + old_len],
                    after.leaves.get(new_index).or_else(|| after.leaves.last()),
                    new_index >= after.leaves.len(),
                )?;
            }
            similar::DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } if old_len > new_len => {
                let anchor_idx = new_index + new_len;
                insert_removed_leaves(
                    &mut frag,
                    &before.leaves[old_index + new_len..old_index + old_len],
                    after.leaves.get(anchor_idx).or_else(|| after.leaves.last()),
                    anchor_idx >= after.leaves.len(),
                )?;
            }
            _ => {}
        }
    }

    for op in ops.iter().copied() {
        match op {
            // The merged copy is what the inline view renders, so a markup-only
            // pair must be tinted here as well as on the split fragments, or the
            // reader sees a plain container with nothing marking the change.
            similar::DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for k in 0..len {
                    let b = &before.leaves[old_index + k];
                    let a = &after.leaves[new_index + k];
                    if markup_only_change(b, a) {
                        tints.push((&a.tag, &a.sourcepos, "md-added"));
                    }
                }
            }
            similar::DiffOp::Delete { .. } => {}
            similar::DiffOp::Insert {
                new_index, new_len, ..
            } => {
                for l in &after.leaves[new_index..new_index + new_len] {
                    tints.push((&l.tag, &l.sourcepos, "md-added"));
                }
            }
            similar::DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                let pairs = old_len.min(new_len);
                for k in 0..pairs {
                    let b = &before.leaves[old_index + k];
                    let a = &after.leaves[new_index + k];
                    if let Some(merged_leaf) = html_token_merge(&b.raw_html, &a.raw_html) {
                        frag = replace_leaf(&frag, &a.tag, &a.sourcepos, &merged_leaf)?;
                    } else {
                        insert_removed_leaves(&mut frag, std::slice::from_ref(b), Some(a), false)?;
                        tints.push((&a.tag, &a.sourcepos, "md-added"));
                    }
                }
                for l in &after.leaves[new_index + pairs..new_index + new_len] {
                    tints.push((&l.tag, &l.sourcepos, "md-added"));
                }
            }
        }
    }

    Some(tint_leaves(&frag, &tints))
}

/// Which side of the leaf diff a fold is reading. The two are mirrors: each
/// asks for the ranges an op touched on its own side, and tests leaves against
/// that side's dirty-line set from `dirty_lines`.
#[derive(Clone, Copy)]
enum Side {
    Before,
    After,
}

/// The two axes `dirty_lines` returns, kept as one value rather than two
/// same-typed parameters: `before`/`after` are adjacent `HashSet<u32>`s with no
/// type difference between them, so a caller passing them positionally could
/// swap the roles and still compile (`coding-style.md` §3, "a call must not
/// compile with its arguments transposed"). `for_side` reads the correct one by
/// the same `Side` a caller already threads for the leaf slices, so the axis is
/// picked once, at the one place that knows it, rather than at every call site.
struct DirtyLines<'a> {
    before: &'a HashSet<u32>,
    after: &'a HashSet<u32>,
}

impl DirtyLines<'_> {
    const fn for_side(&self, side: Side) -> &HashSet<u32> {
        match side {
            Side::Before => self.before,
            Side::After => self.after,
        }
    }
}

/// Edge-to-edge source-line distance from a span to the nearest line in a
/// dirty set — mirrors `lineDistance` in `RenderedDiff.svelte`: a line inside
/// the span is distance 0, an adjacent one is 1, so "within N lines" is
/// exactly Source's N context lines. `u32::MAX` when the set is empty — every
/// leaf on this axis then fails the line test, and only the unconditional
/// markup-only/anchor widening below can still keep one.
fn distance_to_dirty_line(start: u32, end: u32, dirty: &HashSet<u32>) -> u32 {
    dirty
        .iter()
        .map(|&line| start.saturating_sub(line).max(line.saturating_sub(end)))
        .min()
        .unwrap_or(u32::MAX)
}

/// Which leaves of one side must stay visible: every leaf with a source line
/// within `context_lines` of a line `dirty_lines` marked changed on that axis.
/// `None` when there is nothing to fold — either every leaf must stay, or NO
/// leaf changed at all.
///
/// Budgeted in SOURCE LINES, not leaf count: a leaf many indices away can sit
/// closer in lines than an adjacent one (a run of one-line items beside a
/// twenty-line item), and the old leaf-count radius could neither keep the
/// first case nor exclude the second. Reads the same before/after dirty-line
/// sets the row-level classification (`dirty_blocks`) already computed from
/// `dirty_lines`, so the leaf fold, the row fold and the row kinds all answer
/// one question about what changed.
///
/// An `Equal` op holds leaves the signature diff matched, and a leaf's
/// signature is its visible text — so a markup-only edit (unbolding a phrase,
/// relinking a URL) sits inside one and touches no source line at all. Those
/// pairs are tinted, and a fold must keep a leaf the unfolded copy marks as
/// changed, so they widen the keep set unconditionally, same as before. The
/// line rule is the CONTEXT rule; this is the CHANGE rule, and it must survive
/// under either.
///
/// A deleted leaf has no after-axis sourcepos — there is nothing on that side
/// to test a line distance against — so it keeps the op-index anchor the fold
/// always used: the after leaves the deletion falls between.
fn leaves_to_keep(
    ops: &[similar::DiffOp],
    before: &[Leaf],
    after: &[Leaf],
    side: Side,
    dirty: &DirtyLines<'_>,
    context_lines: u32,
) -> Option<Vec<bool>> {
    let leaves = match side {
        Side::Before => before,
        Side::After => after,
    };
    let n = leaves.len();
    if n == 0 {
        return None;
    }
    let dirty_side = dirty.for_side(side);
    let mut keep: Vec<bool> = leaves
        .iter()
        .map(|l| distance_to_dirty_line(l.start_line, l.end_line, dirty_side) <= context_lines)
        .collect();
    for op in ops.iter().copied() {
        if let similar::DiffOp::Equal {
            old_index,
            new_index,
            len,
        } = op
        {
            for k in 0..len {
                if !markup_only_change(&before[old_index + k], &after[new_index + k]) {
                    continue;
                }
                let at = match side {
                    Side::Before => old_index + k,
                    Side::After => new_index + k,
                };
                keep[at] = true;
            }
            continue;
        }
        // An op with no leaf of its own on this side (an insertion read from
        // the before side, a deletion from the after) still anchors at its
        // position, so widen there: the slot it anchors at and one each way.
        let range = match side {
            Side::Before => op.old_range(),
            Side::After => op.new_range(),
        };
        if range.is_empty() {
            let at = range.start.min(n.saturating_sub(1));
            let lo = at.saturating_sub(1);
            let hi = (at + 2).min(n);
            for slot in keep.iter_mut().take(hi).skip(lo) {
                *slot = true;
            }
        }
    }
    let kept = keep.iter().filter(|&&k| k).count();
    (kept > 0 && kept < n).then_some(keep)
}

/// Table-row cells its note's `<td>` must `colspan` to span the row, read off
/// the row's own raw render rather than the table's header — a row can carry
/// its own count fine since every row of one table has the same column count.
fn leaf_colspan(leaf: &Leaf) -> usize {
    leaf.raw_html
        .matches("<td")
        .count()
        .max(leaf.raw_html.matches("<th").count())
        .max(1)
}

/// The marker element a run of `count` dropped leaves leaves behind, shaped to
/// sit legally inside the leaf's own container: a `<li>` for a list (no bullet,
/// styled by `.rendered-fold-note`), a `<tr><td colspan>` for a table so it
/// spans the row rather than leaving empty cells.
fn fold_note_element(tag: &str, count: u32, colspan: usize) -> String {
    let label = format!("{count} item{} hidden", if count == 1 { "" } else { "s" });
    match tag {
        "tr" => {
            format!("<tr class=\"{FOLD_NOTE_CLASS}\"><td colspan=\"{colspan}\">{label}</td></tr>")
        }
        _ => format!("<li class=\"{FOLD_NOTE_CLASS}\">{label}</li>"),
    }
}

/// Drop every not-kept leaf's element from a sourcepos-annotated fragment,
/// leaving one marker element per contiguous run of drops rather than one
/// summary count — so a container with hidden leaves both above and below a
/// change shows a note at each gap (TRUNK-144.4). A leaf whose element cannot
/// be located — the merge rewrote it and stripped its sourcepos — is left in
/// place: degrading to a longer copy beats corrupting the fragment.
fn drop_leaves(frag: &str, leaves: &[Leaf], keep: &[bool]) -> Option<(String, u32)> {
    let mut out = frag.to_string();
    let mut hidden = 0u32;
    let mut i = 0;
    while i < leaves.len() {
        if keep[i] {
            i += 1;
            continue;
        }
        let run_start = i;
        while i < leaves.len() && !keep[i] {
            i += 1;
        }
        let run = &leaves[run_start..i];

        // Every OTHER leaf in the run is dropped outright first, each by its
        // own span, while the first leaf's element still anchors the splice
        // below. Never a range spanning first..last, which would also delete
        // whatever the container puts between leaf elements (a table's
        // `</thead>`/`<tbody>` boundary sits between two `<tr>`s and is not
        // part of either leaf's own span).
        let mut run_hidden = 0u32;
        for leaf in &run[1..] {
            let Some((s, e)) = element_span(&out, &leaf.tag, &leaf.sourcepos) else {
                continue;
            };
            out.replace_range(s..e, "");
            run_hidden += 1;
        }

        // Splice the note in place of the run's first leaf, once every other
        // one is gone — a leaf whose element cannot be located (the merge
        // rewrote it and stripped its sourcepos) is left in place instead,
        // degrading to a longer copy rather than corrupting the fragment.
        if let Some((first_start, first_end)) = element_span(&out, &run[0].tag, &run[0].sourcepos) {
            run_hidden += 1;
            let note = fold_note_element(&run[0].tag, run_hidden, leaf_colspan(&run[0]));
            out.replace_range(first_start..first_end, &note);
        }
        hidden += run_hidden;
    }
    (hidden > 0).then_some((out, hidden))
}

/// Splice removed leaves, tinted red, into the merged copy: before `anchor`'s
/// element, or right after it when the deletion falls at the container's tail
/// (`after_anchor`). A tail insertion also steps over a closing table-section
/// tag and into the next section's opening one, so a row anchored on the
/// header row lands in the body's position, never inside `<thead>`.
fn insert_removed_leaves(
    frag: &mut String,
    removed: &[Leaf],
    anchor: Option<&Leaf>,
    after_anchor: bool,
) -> Option<()> {
    let anchor = anchor?;
    let insertion: String = removed
        .iter()
        .map(|l| tint_outer(&l.raw_html, "md-removed"))
        .collect::<Option<Vec<_>>>()?
        .join("\n");

    let (start, end) = element_span(frag, &anchor.tag, &anchor.sourcepos)?;
    let pos = if after_anchor {
        skip_section_boundary(frag, end)
    } else {
        start
    };
    frag.insert_str(pos, &format!("\n{insertion}\n"));
    Some(())
}

/// Step an insertion point over a closing `</thead>`/`</tbody>` and into a
/// following `<tbody>` when one opens right there.
fn skip_section_boundary(frag: &str, mut pos: usize) -> usize {
    for close in ["</thead>", "</tbody>"] {
        let rest = &frag[pos..];
        let trimmed = rest.trim_start();
        if trimmed.starts_with(close) {
            pos += (rest.len() - trimmed.len()) + close.len();
            break;
        }
    }

    let rest = &frag[pos..];
    let trimmed = rest.trim_start();
    if trimmed.starts_with("<tbody")
        && let Some(gt) = trimmed.find('>')
    {
        pos += (rest.len() - trimmed.len()) + gt + 1;
    }

    pos
}

/// Tint a leaf's raw render by injecting a class on its outer tag.
fn tint_outer(raw: &str, class: &str) -> Option<String> {
    let raw = raw.trim();
    let gt = raw.find('>')?;
    Some(format!("{} class=\"{class}\"{}", &raw[..gt], &raw[gt..]))
}

/// Word-merge one leaf pair and splice both marked copies into their
/// fragments. Both splices must land or neither does: a half-applied pair
/// would mark one copy and wash the other.
fn try_leaf_swap(b: &Leaf, a: &Leaf, before_frag: &mut String, after_frag: &mut String) -> bool {
    let Some((before_marked, after_marked)) = leaf_word_merge(&b.raw_html, &a.raw_html) else {
        return false;
    };
    let Some(next_before) = replace_leaf(before_frag, &b.tag, &b.sourcepos, &before_marked) else {
        return false;
    };
    let Some(next_after) = replace_leaf(after_frag, &a.tag, &a.sourcepos, &after_marked) else {
        return false;
    };

    *before_frag = next_before;
    *after_frag = next_after;
    true
}

/// Inject an `md-*` class onto each leaf element in a sourcepos-annotated
/// fragment, matched by its tag AND `data-sourcepos` together. The leftover
/// `data-sourcepos` attributes are not allowlisted, so ammonia strips them next;
/// only the injected class survives.
///
/// Matching sourcepos alone tinted the `<ul>` of a one-item list rather than its
/// item, and sanitize then stripped that class off the container: the reader got
/// a copy with no mark while `has_tints` still claimed one (TRUNK-112).
fn tint_leaves(sourcepos_html: &str, tints: &[(&str, &str, &str)]) -> String {
    let mut out = sourcepos_html.to_string();
    for (tag, sourcepos, class) in tints {
        let needle = format!("<{tag} data-sourcepos=\"{sourcepos}\"");
        let replacement = format!("<{tag} class=\"{class}\" data-sourcepos=\"{sourcepos}\"");
        out = out.replacen(&needle, &replacement, 1);
    }
    out
}

/// The signature for a container's leaf (a table row or list item): its node
/// type plus its whitespace-collapsed text. The leaf-tint inner diff aligns
/// leaves by these, so a reflowed-but-equal leaf stays untinted.
fn block_signature<'a>(node: &'a comrak::nodes::AstNode<'a>) -> String {
    let mut text = String::new();
    for d in node.descendants() {
        match &d.data.borrow().value {
            NodeValue::Text(t) => {
                text.push_str(t);
                text.push(' ');
            }
            NodeValue::HtmlInline(t) => {
                text.push_str(t);
                text.push(' ');
            }
            NodeValue::Code(c) => {
                text.push_str(&c.literal);
                text.push(' ');
            }
            NodeValue::CodeBlock(c) => {
                text.push_str(&c.literal);
                text.push(' ');
            }
            NodeValue::HtmlBlock(h) => {
                text.push_str(&h.literal);
                text.push(' ');
            }
            _ => {}
        }
    }
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let kind = node.data.borrow().value.xml_node_name();
    format!("{kind}:{normalized}")
}

/// A block whose rendered HTML carries no visible text, shown as its raw
/// markdown source instead. Sanitization strips raw HTML (`render.unsafe` is
/// off, by design), so a `<details>` section or an `<examples>` wrapper renders
/// to nothing at all: a changed one reached the reader as two empty tinted
/// blocks, and an unchanged one as a gap in the document (TRUNK-132).
///
/// The source is escaped into the same `<pre><code>` shell fenced code already
/// uses, with no language class: the block's language is unknown, so it gets
/// the code block's presentation without a highlighter's guess.
fn source_fallback(source: &str) -> String {
    let mut escaped = String::new();
    comrak::html::escape(&mut escaped, source).expect("escaping to a String cannot fail");
    format!("<pre><code>{escaped}</code></pre>\n")
}

/// Read one side of the diff as a string, mapping a `not_found` (the file is
/// absent at this rev — added or deleted) to `None` so the diff renders the present
/// side alone (every block added or removed). Other errors propagate.
fn read_side(
    repo_path: &str,
    file_path: &str,
    rev: &RevSpec,
    state_map: &OpenRepos,
) -> Result<Option<String>, TrunkError> {
    match read_file_at_from_state(repo_path, file_path, rev, state_map) {
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.code == "not_found" => Ok(None),
        Err(e) => Err(e),
    }
}

/// The block-aligned markdown diff for two revisions of a file.
///
/// Resolves `repo_path`, reads `file_path` at both revs, and diffs their markdown
/// blocks. A renamed file is read at `old_path` on the before side, where it
/// lived at that rev. A `not_found` on one side (added/deleted file) is handled
/// by the caller so the present side still renders.
///
/// Each image the file refers to is written as an asset URL that names the
/// repository `asset_repo`, which is how the window that shows the rows names
/// it. That is `repo_path` for a window on this machine. A window on another
/// machine names the repository with the machine in front, and asks its own
/// Trunk for the image by that name.
///
/// # Errors
///
/// Returns `not_open` when `repo_path` names no open repository, and whatever
/// reading either side at its revision returns.
pub fn render_markdown_diff_from_state(
    repo_path: &str,
    asset_repo: &str,
    file_path: &str,
    old_path: Option<&str>,
    before_rev: &RevSpec,
    after_rev: &RevSpec,
    ignore_whitespace: bool,
    context_lines: u32,
    state_map: &OpenRepos,
) -> Result<MarkdownDiff, TrunkError> {
    let before_path = old_path.unwrap_or(file_path);
    let before = read_side(repo_path, before_path, before_rev, state_map)?;
    let after = read_side(repo_path, file_path, after_rev, state_map)?;
    Ok(diff_markdown_blocks(
        before.as_deref().unwrap_or(""),
        after.as_deref().unwrap_or(""),
        asset_repo,
        file_path,
        old_path,
        before_rev,
        after_rev,
        ignore_whitespace,
        context_lines,
    ))
}

/// Split leading `---`-fenced YAML front matter off `md`, returning
/// `(yaml_body, rest_of_document)`. Mirrors comrak's delimiter detection: the doc
/// must open with a `---` line, and the body ends at the next line that is exactly
/// `---` or `...`. `None` when there is no front matter.
fn split_front_matter(md: &str) -> Option<(&str, &str)> {
    let rest = md
        .strip_prefix("---\n")
        .or_else(|| md.strip_prefix("---\r\n"))?;
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let content = line.trim_end_matches(['\r', '\n']);
        if content == "---" || content == "..." {
            return Some((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    None
}

fn prepare_diff_source(md: &str) -> (String, Option<SourceLineRewrite>) {
    // comrak counts lone \r line endings. Normalize before both the line diff
    // and extraction so they agree, and flag files whose Git numbering differs.
    let normalized = normalize_line_endings(md);
    let line_endings_shifted = md.lines().count() != normalized.lines().count();
    let unsupported = line_endings_shifted.then_some(SourceLineRewrite::Unsupported);
    let Some((yaml, rest)) = split_front_matter(&normalized) else {
        return (normalized, unsupported);
    };
    // A valid YAML mapping participates in the block diff as a key/value table.
    // For other YAML, comrak suppresses the front matter without moving the body.
    let Some(table) = front_matter_table_markdown(yaml) else {
        return (normalized, unsupported);
    };
    let rewrite = unsupported.or_else(|| {
        Some(SourceLineRewrite::FrontMatter {
            source_lines: normalized[..normalized.len() - rest.len()].lines().count(),
            rendered_lines: table.lines().count() + 1,
        })
    });
    (format!("{table}\n{rest}"), rewrite)
}

/// Build a `| Field | Value |` markdown table from a front-matter YAML mapping,
/// preserving key order. `None` if the YAML doesn't parse or its root isn't a map.
fn front_matter_table_markdown(yaml: &str) -> Option<String> {
    let docs = yaml_rust::YamlLoader::load_from_str(yaml).ok()?;
    let hash = docs.first()?.as_hash()?;
    let mut table = String::from("| Field | Value |\n| --- | --- |\n");
    for (key, value) in hash {
        let _ = writeln!(
            table,
            "| {} | {} |",
            md_cell(&yaml_inline(key)),
            md_cell(&yaml_inline(value))
        );
    }
    Some(table)
}

/// Render a YAML value as a compact one-line string for a table cell: scalars as
/// themselves, collections inline (`[a, b]`, `{k: v}`).
fn yaml_inline(y: &yaml_rust::Yaml) -> String {
    use yaml_rust::Yaml;
    match y {
        // `Real` keeps its source text rather than round-tripping through a
        // float, which is the same handling `String` gets.
        Yaml::String(s) | Yaml::Real(s) => s.clone(),
        Yaml::Integer(i) => i.to_string(),
        Yaml::Boolean(b) => b.to_string(),
        Yaml::Null => "null".to_string(),
        Yaml::Array(items) => {
            let inner: Vec<String> = items.iter().map(yaml_inline).collect();
            format!("[{}]", inner.join(", "))
        }
        Yaml::Hash(map) => {
            let inner: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", yaml_inline(k), yaml_inline(v)))
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
        Yaml::Alias(_) | Yaml::BadValue => String::new(),
    }
}

/// Escape a string to sit in one GFM table cell: newlines to spaces, `|` escaped.
fn md_cell(s: &str) -> String {
    s.replace(['\r', '\n'], " ").replace('|', "\\|")
}

/// The HTML tag a container's leaf renders as. Empty for anything else, which
/// makes both sourcepos lookups decline rather than guess at the element.
fn leaf_tag(node: &comrak::nodes::AstNode<'_>) -> &'static str {
    match node.data.borrow().value.xml_node_name() {
        // A task-list item is its own comrak node but renders as an ordinary
        // <li>. Omitting it made both lookups decline, so every mark on a task
        // list vanished and the fold stopped folding.
        "item" | "taskitem" => "li",
        "table_row" => "tr",
        _ => "",
    }
}

/// The node whose children are a block's leaves, or `None` when the block has
/// none and takes the whole-fragment path instead.
///
/// A table's and a list's own children are its rows and items. A blockquote's
/// are whatever it wraps, so a quote holding one list or table lends its leaves
/// from that: without this a quoted twenty-item list had no leaves, so nothing
/// to tint and nothing to fold, and it rendered whole while the identical
/// unquoted list folded to three items (TRUNK-103).
///
/// A quote wrapping prose, or several blocks, keeps the single-leaf path: its
/// children are paragraphs, and the word merge already reads the whole quote as
/// one fragment.
fn leaf_parent<'a>(node: &'a comrak::nodes::AstNode<'a>) -> Option<&'a comrak::nodes::AstNode<'a>> {
    fn is_container(node: &comrak::nodes::AstNode<'_>) -> bool {
        let kind = node.data.borrow().value.xml_node_name();
        kind == "table" || kind == "list"
    }

    if is_container(node) {
        return Some(node);
    }
    if node.data.borrow().value.xml_node_name() != "block_quote" {
        return None;
    }
    let mut children = node.children();
    let only = children.next().filter(|_| children.next().is_none())?;
    is_container(only).then_some(only)
}

/// Parse a document and reduce each top-level block (direct child of the comrak
/// root) to a `Block`. `markdown` must already be front-matter-rewritten
/// (`front_matter_as_table`) — the caller line-diffs that same text, keeping the
/// block spans and the diff in one coordinate system; a rewrite that failed
/// leaves raw front matter, which comrak parses and this filter suppresses.
/// Images are rewritten once over the whole tree first, so each fragment
/// resolves them like the whole-doc render would.
fn extract_blocks(markdown: &str, asset_repo: &str, file_path: &str, rev: &RevSpec) -> Vec<Block> {
    let arena = comrak::Arena::new();
    let options = build_options();
    let mut options_sp = build_options();
    options_sp.render.sourcepos = true;
    let root = comrak::parse_document(&arena, markdown, &options);
    apply_image_rewrite(root, &build_image_rewrite(asset_repo, file_path, rev));
    let lines: Vec<&str> = markdown.lines().collect();
    root.children()
        .filter(|n| !matches!(n.data.borrow().value, NodeValue::FrontMatter(_)))
        .map(|n| {
            let kind = n.data.borrow().value.xml_node_name();
            let raw = format_node(n, &options);
            let (leaves, sourcepos_html, raw_html) = leaf_parent(n).map_or_else(
                || (Vec::new(), String::new(), raw.clone()),
                |container| {
                    let leaves = container
                        .children()
                        .map(|c| {
                            let sp = c.data.borrow().sourcepos;
                            Leaf {
                                signature: block_signature(c),
                                sourcepos: sp.to_string(),
                                raw_html: strip_table_section(&format_node(c, &options))
                                    .to_string(),
                                tag: leaf_tag(c).to_string(),
                                start_line: u32::try_from(sp.start.line).unwrap_or(u32::MAX),
                                end_line: u32::try_from(sp.end.line).unwrap_or(u32::MAX),
                            }
                        })
                        .collect();
                    (leaves, format_node(n, &options_sp), String::new())
                },
            );
            let sourcepos = n.data.borrow().sourcepos;
            let (start_line, end_line) = (sourcepos.start.line, sourcepos.end.line);
            // Raw HTML sanitizes away to nothing; such a block shows its
            // source rather than reaching the reader blank (TRUNK-132). Decided
            // here, once, so every row kind — changed, added, removed and the
            // unchanged context between them — inherits it.
            let sanitized = sanitize_html(&raw);
            let source = lines[start_line - 1..end_line.min(lines.len())].join("\n");
            // `visible` is the wrong test for the source: it strips anything
            // between angle brackets, so `<keep>` reads as empty text when it
            // is the very content to show. The source is judged by its own
            // characters instead.
            let html = if shows_nothing(&sanitized) && !source.trim().is_empty() {
                source_fallback(&source)
            } else {
                sanitized
            };
            Block {
                kind: kind.to_string(),
                html,
                raw_html,
                source,
                leaves,
                sourcepos_html,
                start_line: u32::try_from(start_line).unwrap_or(u32::MAX),
                end_line: u32::try_from(end_line).unwrap_or(u32::MAX),
            }
        })
        .collect()
}

/// A file's raw bytes at `rev`.
///
/// Resolves `repo_path` to its open repo, then reads `file_path` at `rev`.
///
/// # Errors
///
/// Returns `not_open` when `repo_path` names no open repository, and whatever
/// reading the file at that revision returns.
pub fn read_file_at_from_state(
    repo_path: &str,
    file_path: &str,
    rev: &RevSpec,
    state_map: &OpenRepos,
) -> Result<Vec<u8>, TrunkError> {
    let repo = state_map.open(repo_path)?;
    read_file_at_inner(&repo, file_path, rev)
}

/// Build the scheme-less-image → `trunk-asset://asset/?repo=&rev=&path=` rewrite
/// for a file at a rev: repo + rev + path ride as percent-encoded query params so
/// filesystem paths with spaces/slashes and the repo key survive intact. Shared by
/// the whole-doc renderer and the per-block diff path so per-block images resolve
/// identically. Remote (`http(s)`) and anchor URLs are left untouched.
fn build_image_rewrite(
    asset_repo: &str,
    file_path: &str,
    rev: &RevSpec,
) -> impl Fn(&str) -> Option<String> {
    let base_dir = Path::new(file_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let asset_in = asset_prefix(asset_repo);
    let rev_q = pct_encode(&rev.to_url_token());
    move |url: &str| {
        if url.is_empty() || url.starts_with('#') || has_url_scheme(url) {
            None
        } else {
            let path_q = pct_encode(&resolve_relative(&base_dir, url));
            Some(format!("{asset_in}rev={rev_q}&path={path_q}"))
        }
    }
}

/// How the URL of every asset in the repository `repo` names begins, up to and
/// including the separator that ends the repository's name.
#[must_use]
pub fn asset_prefix(repo: &str) -> String {
    format!("trunk-asset://asset/?repo={}&", pct_encode(repo))
}

/// Cache key for a block diff — `Some` only when both revs are immutable commits,
/// so working-tree/index diffs always recompute (they move on every `repo-changed`).
/// The old path is part of the key: one new path diffed from two different old
/// paths is two different diffs. `context_lines` is part of it too: it changes
/// which leaves the hunk-mode fold keeps, so a changed setting must miss the
/// cache rather than serve a fold computed under the old value. `asset_repo` is
/// part of it because every image URL in the rows carries it.
fn diff_cache_key(
    repo_path: &str,
    asset_repo: &str,
    file_path: &str,
    old_path: Option<&str>,
    before_rev: &RevSpec,
    after_rev: &RevSpec,
    ignore_whitespace: bool,
    context_lines: u32,
) -> Option<String> {
    let old_path = old_path.unwrap_or_default();
    match (before_rev, after_rev) {
        (RevSpec::Commit { oid: before }, RevSpec::Commit { oid: after }) => Some(format!(
            "{repo_path}\u{1f}{asset_repo}\u{1f}{file_path}\u{1f}{old_path}\u{1f}{before}\u{1f}{after}\u{1f}{ignore_whitespace}\u{1f}{context_lines}"
        )),
        _ => None,
    }
}

/// # Errors
///
/// Returns the inner error as JSON, which is what the frontend parses, or
/// `spawn_error` when the blocking task cannot be joined.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
#[tauri::command]
pub async fn render_markdown_diff(
    activity: crate::activity::Activity,
    path: String,
    asset_repo: String,
    file_path: String,
    old_path: Option<String>,
    before_rev: RevSpec,
    after_rev: RevSpec,
    ignore_whitespace: bool,
    context_lines: u32,
    state: State<'_, RepoState>,
    cache: State<'_, MarkdownDiffCache>,
) -> Result<MarkdownDiff, String> {
    let cache_key = diff_cache_key(
        &path,
        &asset_repo,
        &file_path,
        old_path.as_deref(),
        &before_rev,
        &after_rev,
        ignore_whitespace,
        context_lines,
    );
    if let Some(ref key) = cache_key
        && let Some(hit) = cache.0.lock().unwrap().get(key).cloned()
    {
        return Ok(hit);
    }

    let state_map = state.snapshot();
    let diff = activity
        .spawn_blocking(move || {
            render_markdown_diff_from_state(
                &path,
                &asset_repo,
                &file_path,
                old_path.as_deref(),
                &before_rev,
                &after_rev,
                ignore_whitespace,
                context_lines,
                &state_map,
            )
        })
        .await
        .map_err(|e| TrunkError::new("spawn_error", e.to_string()).to_json())?
        .map_err(|e| e.to_json())?;

    if let Some(key) = cache_key {
        cache_put(&mut cache.0.lock().unwrap(), key, diff.clone());
    }
    Ok(diff)
}

/// Wraps the existing diff highlighter (`syntax.rs`) as a comrak codefence
/// adapter so fenced code emits byte-identical `--color-syn-*` classes — one
/// highlighting vocabulary shared by diffs and rendered markdown. Unknown
/// languages fall through to escaped, unhighlighted text.
struct TrunkSyntaxAdapter;

impl SyntaxHighlighterAdapter for TrunkSyntaxAdapter {
    fn write_highlighted(
        &self,
        output: &mut dyn FmtWrite,
        lang: Option<&str>,
        code: &str,
    ) -> std::fmt::Result {
        match lang.and_then(syntax::create_highlighter_by_token) {
            Some(mut hl) => write_highlighted_lines(output, &mut hl, code),
            None => comrak::html::escape(output, code),
        }
    }

    fn write_pre_tag(
        &self,
        output: &mut dyn FmtWrite,
        attributes: HashMap<&'static str, Cow<'_, str>>,
    ) -> std::fmt::Result {
        comrak::html::write_opening_tag(output, "pre", attributes)
    }

    fn write_code_tag(
        &self,
        output: &mut dyn FmtWrite,
        attributes: HashMap<&'static str, Cow<'_, str>>,
    ) -> std::fmt::Result {
        comrak::html::write_opening_tag(output, "code", attributes)
    }
}

fn write_highlighted_lines(
    output: &mut dyn FmtWrite,
    hl: &mut syntect::easy::HighlightLines<'_>,
    code: &str,
) -> std::fmt::Result {
    let mut lines = code.split('\n').peekable();
    while let Some(line) = lines.next() {
        let tokens = syntax::highlight_line_with(hl, line);
        let spans =
            syntax::merge_spans(&tokens, &[], u32::try_from(line.len()).unwrap_or(u32::MAX));
        if spans.is_empty() {
            comrak::html::escape(output, line)?;
        } else {
            for s in spans {
                let slice = &line[s.start as usize..s.end as usize];
                if s.syntax_class.is_empty() {
                    comrak::html::escape(output, slice)?;
                } else {
                    write!(output, "<span class=\"{}\">", s.syntax_class)?;
                    comrak::html::escape(output, slice)?;
                    output.write_str("</span>")?;
                }
            }
        }
        if lines.peek().is_some() {
            output.write_str("\n")?;
        }
    }
    Ok(())
}

/// Render GFM markdown → sanitized HTML. `rewrite_image` maps an image URL to a
/// replacement (or None to leave it) — the caller supplies the `trunk-asset://` rewrite
/// for local images; tests pass a no-op.
///
/// Raw HTML is stripped and dangerous hrefs emptied (comrak `render.unsafe` off), then
/// ammonia re-checks as defense-in-depth so a `{@html}` on the frontend can't execute
/// injected markup.
pub fn render_markdown_html(
    markdown: &str,
    rewrite_image: &dyn Fn(&str) -> Option<String>,
) -> String {
    render_html(markdown, &build_options(), rewrite_image)
}

fn render_html(
    markdown: &str,
    options: &comrak::Options<'_>,
    rewrite_image: &dyn Fn(&str) -> Option<String>,
) -> String {
    let arena = comrak::Arena::new();
    let root = comrak::parse_document(&arena, markdown, options);
    apply_image_rewrite(root, rewrite_image);
    sanitize_html(&format_node(root, options))
}

/// The comrak options shared by the whole-doc renderer and the per-block diff
/// path, so both parse identically. Front matter is delimited by `---` so comrak
/// excludes it from the prose body (without it, `---` reads as a thematic break
/// and the YAML leaks as a run-on paragraph). `render.unsafe` stays off: raw HTML
/// is stripped and dangerous hrefs emptied, with ammonia as the authoritative
/// second layer.
fn build_options() -> comrak::Options<'static> {
    let mut options = comrak::Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.extension.autolink = true;
    options.extension.front_matter_delimiter = Some("---".to_string());
    options.render.r#unsafe = false;
    options
}

/// Rewrite scheme-less image URLs across the whole tree before formatting, so a
/// per-block fragment resolves its images identically to the whole-doc render.
fn apply_image_rewrite<'a>(
    root: &'a comrak::nodes::AstNode<'a>,
    rewrite_image: &dyn Fn(&str) -> Option<String>,
) {
    for node in root.descendants() {
        let mut data = node.data.borrow_mut();
        if let NodeValue::Image(link) = &mut data.value
            && let Some(new_url) = rewrite_image(&link.url)
        {
            link.url = new_url;
        }
    }
}

/// Format one AST node to raw, `UNsanitized` HTML. Given a top-level block node
/// (not the document root) comrak emits only that block's fragment — the diff
/// path relies on this to render one fragment per block.
fn format_node<'a>(node: &'a comrak::nodes::AstNode<'a>, options: &comrak::Options<'_>) -> String {
    let adapter = TrunkSyntaxAdapter;
    let mut plugins = comrak::options::Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&adapter);
    let mut html = String::new();
    comrak::format_html_with_plugins(node, options, &mut html, &plugins)
        .expect("formatting to a String cannot fail");
    html
}

/// True if `url` begins with a URI scheme (`scheme:`), per RFC 3986. Scheme-ful
/// URLs (http:, https:, mailto:, data:) are left alone; scheme-less ones are
/// local paths rewritten to `trunk-asset://`.
fn has_url_scheme(url: &str) -> bool {
    let mut chars = url.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    for c in chars {
        if c == ':' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
            return false;
        }
    }
    false
}

/// Resolve a scheme-less image URL against the markdown file's directory,
/// collapsing `.`/`..` into a normalized repo-relative POSIX path. A leading `/`
/// resolves from the repo root.
fn resolve_relative(base_dir: &str, url: &str) -> String {
    // A leading slash resolves from the repo root, so the base is dropped.
    let combined = match url.strip_prefix('/') {
        Some(rooted) => rooted.to_string(),
        None if base_dir.is_empty() => url.to_string(),
        None => format!("{base_dir}/{url}"),
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in combined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Percent-encode a string for use as a URL query value (RFC 3986 unreserved
/// set preserved, everything else `%XX`). Space becomes `%20`, never `+`, so
/// `Url::query_pairs` decodes it back exactly.
fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char);
            }
            _ => write!(out, "%{b:02X}").expect("writing to a String cannot fail"),
        }
    }
    out
}

/// The extensions the webview draws as images, shared with the frontend, which
/// offers an image view only for these.
static IMAGE_TYPES: std::sync::LazyLock<HashMap<String, String>> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/lib/image-types.json"))
        .expect("the image type table is a JSON object of strings")
});

fn mime_for_ext(path: &str) -> &'static str {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .and_then(|ext| IMAGE_TYPES.get(&ext.to_ascii_lowercase()))
        .map_or("application/octet-stream", String::as_str)
}

/// What a `trunk-asset://asset/?repo=&rev=&path=` URL names: a file of a
/// repository at a revision.
#[derive(Debug, PartialEq, Eq)]
pub struct Asset {
    /// The repository, as whoever wrote the URL names it.
    pub repo: String,
    pub rev: RevSpec,
    pub path: String,
}

impl Asset {
    /// Decode the URL into what it names. `Url::query_pairs` percent-decodes
    /// automatically.
    ///
    /// # Errors
    ///
    /// Returns `bad_uri` when the URL does not parse or omits a parameter, and
    /// `invalid_rev` when its `rev` is not a revision token.
    pub fn parse(uri: &str) -> Result<Self, TrunkError> {
        let url = tauri::Url::parse(uri).map_err(|e| TrunkError::new("bad_uri", e.to_string()))?;
        let (mut repo, mut rev_tok, mut path) = (None, None, None);
        for (k, v) in url.query_pairs() {
            match k.as_ref() {
                "repo" => repo = Some(v.into_owned()),
                "rev" => rev_tok = Some(v.into_owned()),
                "path" => path = Some(v.into_owned()),
                _ => {}
            }
        }
        let repo = repo.ok_or_else(|| TrunkError::new("bad_uri", "missing repo"))?;
        let rev = RevSpec::from_url_token(
            &rev_tok.ok_or_else(|| TrunkError::new("bad_uri", "missing rev"))?,
        )?;
        let path = path.ok_or_else(|| TrunkError::new("bad_uri", "missing path"))?;

        Ok(Self { repo, rev, path })
    }

    /// The URL of the same file at the same revision in the repository `repo`
    /// names.
    #[must_use]
    pub fn url_in(&self, repo: &str) -> String {
        format!(
            "{}rev={}&path={}",
            asset_prefix(repo),
            pct_encode(&self.rev.to_url_token()),
            pct_encode(&self.path)
        )
    }

    /// The type the file is served as: the image type its extension names, and
    /// for any other extension bytes the webview draws as nothing.
    #[must_use]
    pub fn mime(&self) -> &'static str {
        mime_for_ext(&self.path)
    }
}

/// Serve a `trunk-asset://` URL as bytes plus a MIME type.
///
/// Backs the custom protocol handler wired in lib.rs, reading the file as the
/// rendered diff does, so the working-tree path-escape guard applies to images
/// too.
///
/// # Errors
///
/// Returns `bad_uri` when the URL does not parse or omits a parameter,
/// `invalid_rev` when its `rev` is not a revision token, `not_open` when it
/// names no open repository, and whatever reading the file at that revision
/// returns.
///
/// # Panics
///
/// Panics when one of the shared state locks it takes is poisoned.
pub fn resolve_trunk_asset<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    uri: &str,
) -> Result<(Vec<u8>, &'static str), TrunkError> {
    use tauri::Manager;
    let asset = Asset::parse(uri)?;
    let state = app.state::<RepoState>();
    let state_map = state.snapshot();
    let bytes = read_file_at_from_state(&asset.repo, &asset.path, &asset.rev, &state_map)?;
    Ok((bytes, asset.mime()))
}

/// Render a review comment's markdown body to sanitized HTML.
///
/// Comment text has no file or rev, so scheme-less image URLs are not
/// rewritten. Relative images have nothing to resolve against and the sanitizer
/// drops them; remote `http(s)` images render.
///
/// A comment renders as GitHub renders one: each line break the writer typed
/// stays a line break, and a leading `---` is a rule rather than the start of
/// front matter, which would hide the text under it.
#[must_use]
pub fn render_comment_text(text: &str) -> String {
    let mut options = build_options();
    options.render.hardbreaks = true;
    options.extension.front_matter_delimiter = None;
    render_html(text, &options, &|_| None)
}

/// A comment's text as its card will show it, for the editor's preview.
#[tauri::command]
#[must_use]
pub fn render_comment_preview(_activity: crate::activity::Activity, text: &str) -> String {
    render_comment_text(text)
}

fn sanitize_html(html: &str) -> String {
    let mut builder = ammonia::Builder::default();
    builder
        .add_tags(["span", "input"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("td", ["colspan"])
        .add_url_schemes(["trunk-asset"])
        .add_allowed_classes("span", SYN_CLASSES.iter().copied())
        .add_allowed_classes("tr", MD_TINT_CLASSES.iter().copied())
        .add_allowed_classes("li", MD_TINT_CLASSES.iter().copied())
        .add_allowed_classes("del", MD_WORD_CLASSES.iter().copied())
        .add_allowed_classes("ins", MD_WORD_CLASSES.iter().copied())
        .add_allowed_classes("li", [FOLD_NOTE_CLASS])
        .add_allowed_classes("tr", [FOLD_NOTE_CLASS]);
    builder.clean(html).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::TempDir;
    use trunk_git::blob_reader::test_repo::{sig, with_three_revs};

    fn no_rewrite(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn a_comment_keeps_each_line_it_was_written_on() {
        let html = render_comment_text("Agreed, but\nsee the second point.");

        assert!(html.contains("Agreed, but<br>"), "{html}");
    }

    #[test]
    fn a_comment_opening_with_a_rule_keeps_the_text_under_it() {
        let html = render_comment_text("---\nnot front matter\n---\n\nbody");

        assert!(html.contains("not front matter"), "{html}");
    }

    /// The app's own default (`src/lib/store.ts` `getDiffContextLines`), used
    /// by every test that isn't itself about the context-lines value.
    const DEFAULT_CONTEXT_LINES: u32 = 3;

    /// The full markdown diff of two docs; repo/file/rev args (image resolution
    /// only) are irrelevant to row semantics and defaulted.
    fn diff_md(before: &str, after: &str) -> MarkdownDiff {
        diff_md_ws(before, after, false)
    }

    fn diff_md_ws(before: &str, after: &str, ignore_whitespace: bool) -> MarkdownDiff {
        diff_md_context(before, after, ignore_whitespace, DEFAULT_CONTEXT_LINES)
    }

    fn diff_md_context(
        before: &str,
        after: &str,
        ignore_whitespace: bool,
        context_lines: u32,
    ) -> MarkdownDiff {
        diff_markdown_blocks(
            before,
            after,
            "/r",
            "d.md",
            None,
            &RevSpec::Head,
            &RevSpec::WorkingTree,
            ignore_whitespace,
            context_lines,
        )
    }

    /// How many gap-note elements a folded fragment carries — one per
    /// contiguous run of dropped leaves, in place of the old single count.
    fn fold_note_count(html: &str) -> usize {
        html.matches("rendered-fold-note").count()
    }

    /// The single merged copy of the one `Changed` row a test produced — what
    /// the inline view puts on screen.
    fn merged_of(rows: &[DiffRow]) -> String {
        let merged: Vec<&String> = rows
            .iter()
            .filter_map(|r| match r {
                DiffRow::Changed { merged_html, .. } => merged_html.as_ref(),
                _ => None,
            })
            .collect();
        assert_eq!(merged.len(), 1, "exactly one merged Changed row: {rows:?}");
        merged[0].clone()
    }

    /// Whether any `<img>` sits inside a del/ins word-mark run — the reader
    /// seeing an image struck through or freshly inserted.
    fn marks_an_image(html: &str) -> bool {
        for (open, close, element) in [
            ("<del class=\"md-word-delete\">", "</del>", "<del"),
            ("<ins class=\"md-word-add\">", "</ins>", "<ins"),
        ] {
            let mut rest = html;
            while let Some(start) = rest.find(open) {
                // A mark run can wrap the same element it is made of
                // (`~~strike~~` renders `<del>`), so track depth rather than
                // stopping at the first close, which may be an inner one.
                let mut depth = 1usize;
                let mut scan = &rest[start + open.len()..];
                loop {
                    let next_open = scan.find(element);
                    let next_close = scan.find(close);
                    match (next_open, next_close) {
                        (Some(o), Some(c)) if o < c => {
                            if scan[..o].contains("<img") {
                                return true;
                            }
                            depth += 1;
                            scan = &scan[o + element.len()..];
                        }
                        (_, Some(c)) => {
                            if scan[..c].contains("<img") {
                                return true;
                            }
                            depth -= 1;
                            scan = &scan[c + close.len()..];
                            if depth == 0 {
                                break;
                            }
                        }
                        (_, None) => {
                            if scan.contains("<img") {
                                return true;
                            }
                            scan = "";
                            break;
                        }
                    }
                }
                rest = scan;
            }
        }
        false
    }

    fn diff_rows(before: &str, after: &str) -> Vec<DiffRow> {
        diff_md(before, after).rows
    }

    /// The risk the design named directly: with no unconditional neighbour
    /// left, a keep set built from an empty (or irrelevant) dirty-line set can
    /// come back with nothing kept at all. `leaves_to_keep` must still return
    /// `None` in that case — the fold-never-empties-a-block invariant —
    /// exercised here at the unit the invariant actually lives in, since the
    /// full pipeline never manages to pass it an all-false case (the changed
    /// leaf's own line is always in the real dirty set).
    #[test]
    fn an_irrelevant_dirty_set_yields_no_keep_set_rather_than_an_empty_one() {
        let leaves = blocks_of(&list_doc(5, 99, "")).remove(0).leaves;
        let sigs: Vec<String> = leaves.iter().map(|l| l.signature.clone()).collect();
        let mut other_sigs = sigs.clone();
        other_sigs[2] = "item 2 changed".to_string();
        let ops = similar::capture_diff_slices(similar::Algorithm::Myers, &sigs, &other_sigs);
        let empty_dirty = HashSet::new();
        let dirty = DirtyLines {
            before: &empty_dirty,
            after: &empty_dirty,
        };

        let keep = leaves_to_keep(&ops, &leaves, &leaves, Side::After, &dirty, 0);
        assert!(
            keep.is_none(),
            "an empty dirty set must not fold to an all-hidden container: {keep:?}"
        );
    }

    /// A relinked URL changes no source line the document-level diff marks
    /// dirty in the sense that matters here: it sits far outside the context
    /// window of the item that genuinely changed. The line rule alone would
    /// hide it; `markup_only_change`'s unconditional widening must still keep
    /// it, same as before this fold measured in source lines.
    #[test]
    fn a_relinked_leaf_outside_the_context_window_still_shows_in_hunk_mode() {
        let before = list_doc(20, 10, "old").replace("- item 0", "- item 0 [x](http://a.example)");
        let after = list_doc(20, 10, "new").replace("- item 0", "- item 0 [x](http://b.example)");
        let rows = diff_md_context(&before, &after, false, 0).rows;
        let DiffRow::Changed {
            hunk_merged_html, ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        let folded = hunk_merged_html.as_ref().expect("the long list folds");
        assert!(
            folded.contains("item 0"),
            "the relinked item survives the fold despite sitting outside the window: {folded}"
        );
        assert!(
            folded.contains("http://b.example"),
            "and keeps its new target: {folded}"
        );
    }

    fn blocks_of(markdown: &str) -> Vec<Block> {
        extract_blocks(markdown, "/r", "d.md", &RevSpec::Head)
    }

    /// One letter per row in reading order — Unchanged, Added, Removed, Changed.
    /// The alignment rules are about which row kind lands where, so the sequence
    /// is the whole assertion and spelling out four fields per row buries it.
    fn row_kinds(before: &str, after: &str) -> String {
        kinds(&diff_rows(before, after))
    }

    fn kinds(rows: &[DiffRow]) -> String {
        rows.iter()
            .map(|r| match r {
                DiffRow::Unchanged { .. } => 'U',
                DiffRow::Added { .. } => 'A',
                DiffRow::Removed { .. } => 'R',
                DiffRow::Changed { .. } => 'C',
            })
            .collect()
    }

    /// A list of `n` items, with item `changed_at` (0-based) carrying `text`.
    fn list_doc(n: usize, changed_at: usize, text: &str) -> String {
        (0..n)
            .map(|i| {
                if i == changed_at {
                    format!("- item {i} {text}")
                } else {
                    format!("- item {i}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_quote_that_stops_being_a_container_still_shows_both_sides() {
        // Leaf-bearing-ness follows a quote's CONTENT, so the two sides of one
        // Changed row can disagree: a quoted list gains a paragraph and the
        // after side is no longer a container. The container path reads the
        // after side's sourcepos_html, which a non-container leaves empty, and
        // the reader lost the whole new side.
        for (before, after) in [
            ("> - one\n> - two", "> - one\n> - two\n>\n> tail"),
            ("> - one\n> - two", "> just prose now"),
            ("> - one\n> - two", "> # heading"),
            ("> just prose", "> - one\n> - two"),
        ] {
            let rows = diff_rows(before, after);
            let DiffRow::Changed {
                before_html,
                after_html,
                merged_html,
                ..
            } = &rows[0]
            else {
                panic!("one changed quote: {before:?} -> {after:?}: {rows:?}");
            };

            let shown = merged_html.as_deref().unwrap_or(after_html);
            assert!(
                !shows_nothing(shown),
                "the new side is on screen: {before:?} -> {after:?}: {rows:?}"
            );
            assert!(
                !shows_nothing(before_html),
                "and so is the old one: {before:?} -> {after:?}: {rows:?}"
            );
        }
    }

    #[test]
    fn a_prose_blockquote_keeps_the_whole_fragment_path() {
        // Only a quote wrapping ONE container lends its leaves. Prose, or
        // several blocks, keeps the word merge over the whole quote.
        for (before, after) in [
            ("> hello there world", "> hello brave world"),
            ("> one para\n>\n> two para", "> one para\n>\n> two EDITED"),
        ] {
            let rows = diff_rows(before, after);
            let DiffRow::Changed {
                before_html,
                after_html,
                merged_html,
                ..
            } = &rows[0]
            else {
                panic!("one changed quote: {rows:?}");
            };

            assert!(
                !before_html.contains("md-removed") && !after_html.contains("md-added"),
                "no leaves, so no leaf tint: {rows:?}"
            );
            let merged = merged_html.as_deref().expect("the word merge runs");
            assert!(
                merged.contains("md-word-add"),
                "the changed words are marked: {merged}"
            );
        }
    }

    #[test]
    fn a_changed_quoted_list_still_marks_which_item_changed() {
        let rows = diff_rows(
            "> - one\n> - old two\n> - three",
            "> - one\n> - new two\n> - three",
        );
        let merged = merged_of(&rows);

        assert!(illegible_rows(&rows).is_empty(), "{rows:?}");
        assert!(
            merged.contains("md-word-delete\">old") || merged.contains("md-removed"),
            "the item that changed is marked: {merged}"
        );
    }

    #[test]
    fn has_tints_reports_the_shipped_fragments_not_the_intent() {
        // Derived from the tint LIST, this flag claimed a mark whenever one was
        // pushed, even where the lookup found no element to put it on and the
        // reader got a plain copy. The frontend drops the block wash on the
        // claim and illegible_rows trusts it, so a false one left the reader
        // nothing and the gate blind to it.
        let tinted_rows = diff_rows("- one\n- two", "- ONE\n- two");
        let DiffRow::Changed {
            has_tints,
            after_html,
            ..
        } = &tinted_rows[0]
        else {
            panic!("a changed list: {tinted_rows:?}");
        };
        assert!(has_tints, "a landed tint is reported: {after_html}");
        assert!(
            after_html.contains("class=\"md-added\""),
            "and it really is in the shipped fragment: {after_html}"
        );

        // A code block has no leaves, so no tint is ever pushed or landed.
        let untinted = diff_rows("```\nlet x = 1;\n```", "```\nlet x = 2;\n```");
        let DiffRow::Changed { has_tints, .. } = &untinted[0] else {
            panic!("a changed code block: {untinted:?}");
        };
        assert!(!has_tints, "nothing landed, nothing claimed: {untinted:?}");
    }

    #[test]
    fn a_task_list_item_is_marked_like_any_other_item() {
        // comrak gives a task-list item its own node name, but it renders as an
        // ordinary <li>. Leaving it out of leaf_tag made both lookups decline,
        // so a task list lost every mark and stopped folding entirely.
        let rows = diff_rows("- [ ] one\n- [ ] two", "- [ ] ONE\n- [ ] two");
        let merged = merged_of(&rows);

        assert!(illegible_rows(&rows).is_empty(), "{rows:?}");
        assert!(
            marks(&merged) > 0,
            "the changed task item is marked: {merged}"
        );
    }

    #[test]
    fn a_long_task_list_still_folds() {
        let doc = |n: &str| {
            (0..20)
                .map(|i| {
                    if i == 9 {
                        format!("- [ ] step {n}")
                    } else {
                        format!("- [ ] step {i}")
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let rows = diff_rows(&doc("nine"), &doc("NINE"));
        let DiffRow::Changed {
            hunk_merged_html, ..
        } = &rows[0]
        else {
            panic!("one changed task list: {rows:?}");
        };

        let folded = hunk_merged_html
            .as_deref()
            .expect("a twenty-item list folds");
        assert!(fold_note_count(folded) > 0, "items are hidden: {folded}");
        assert!(marks(folded) > 0, "the fold keeps the mark: {folded}");
    }

    #[test]
    fn a_one_item_list_marks_the_item_inside_the_list() {
        // comrak gives a single-item list the same data-sourcepos for the <ul>
        // and its only <li>, so a lookup matching the first of them operated on
        // the container: the removed item was spliced OUTSIDE the list.
        for (before, after) in [("- one", "- ONE"), ("> - one", "> - ONE")] {
            let rows = diff_rows(before, after);
            let merged = merged_of(&rows);

            assert!(
                illegible_rows(&rows).is_empty(),
                "{before:?} -> {after:?}: {rows:?}"
            );
            let list_open = merged.find("<ul>").expect("a list");
            let removed = merged
                .find("md-removed")
                .expect("the removed item is marked");
            assert!(
                removed > list_open,
                "the removed item sits inside the list: {merged}"
            );
        }
    }

    #[test]
    fn a_markup_only_edit_in_a_one_item_list_is_visible_to_the_reader() {
        // The tint landed on the <ul>, where sanitize strips it, leaving a copy
        // with no mark at all while has_tints still claimed one — so the gate
        // passed a row the reader sees as unchanged.
        let rows = diff_rows("- **one**", "- one");
        let merged = merged_of(&rows);

        assert!(
            marks(&merged) > 0,
            "the reader sees a mark on the copy shown: {merged}"
        );
        assert!(illegible_rows(&rows).is_empty(), "{rows:?}");
    }

    #[test]
    fn a_one_row_table_marks_the_row_inside_the_table() {
        let rows = diff_rows("| a |\n| - |\n| x |", "| a |\n| - |\n| Y |");
        let merged = merged_of(&rows);

        assert!(illegible_rows(&rows).is_empty(), "{rows:?}");
        let body = merged.find("<tbody>").expect("a table body");
        let removed = merged
            .find("md-removed")
            .expect("the removed row is marked");
        assert!(removed > body, "the removed row sits in the body: {merged}");
    }

    #[test]
    fn a_long_quoted_list_folds_like_the_same_list_unquoted() {
        // A blockquote took the single-leaf path, so a quoted list had no
        // leaves: nothing to tint and nothing to fold. The reader scanned all
        // twenty items of a quote to find the one edit, while the identical
        // unquoted list folded to three.
        let quoted = |text: &str| {
            list_doc(20, 9, text)
                .lines()
                .map(|l| format!("> {l}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let rows = diff_rows(&quoted("old"), &quoted("new"));
        let DiffRow::Changed {
            has_tints,
            hunk_merged_html,
            ..
        } = &rows[0]
        else {
            panic!("one changed quote: {rows:?}");
        };

        assert!(has_tints, "the changed item is marked: {rows:?}");
        let folded = hunk_merged_html
            .as_deref()
            .expect("a twenty-item quoted list folds");
        assert!(fold_note_count(folded) > 0, "items are hidden: {folded}");
        assert!(
            folded.contains("item 9"),
            "the changed item survives the fold: {folded}"
        );
        assert!(
            !folded.contains("item 0"),
            "a distant unchanged item is hidden: {folded}"
        );
    }

    /// The reported defect (TRUNK-93): a long list with ONE changed item must
    /// not ship every item to the hunk view. The changed row carries a folded
    /// copy holding the changed leaf plus its adjacent context, and a count of
    /// what it hid — the full copy stays for full mode.
    #[test]
    fn changed_container_carries_a_folded_copy_holding_only_the_changed_leaf_and_context() {
        let before = list_doc(20, 10, "old");
        let after = list_doc(20, 10, "new");
        let rows = diff_rows(&before, &after);
        assert_eq!(kinds(&rows), "C", "{rows:?}");
        let DiffRow::Changed {
            merged_html,
            hunk_merged_html,
            ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        let full = merged_html.as_ref().expect("merged copy");
        assert_eq!(
            full.matches("<li").count(),
            20,
            "full copy keeps every item"
        );

        let folded = hunk_merged_html.as_ref().expect("folded copy");
        // Items 7-13 survive: one-line items, so a 3-line context window
        // reaches 3 whole neighbours each side of the change at item 10. Two
        // gaps (above and below) each leave one note element behind.
        assert_eq!(
            folded.matches("<li").count() - fold_note_count(folded),
            7,
            "{folded}"
        );
        for i in 7..=13 {
            assert!(folded.contains(&format!("item {i}")), "{folded}");
        }
        assert!(!folded.contains("item 6<"), "{folded}");
        assert!(!folded.contains("item 14<"), "{folded}");
        assert_eq!(fold_note_count(folded), 2, "{folded}");
    }

    /// The fold removes whole elements, so its output must nest as cleanly as
    /// the copy it came from — checked with the independent balance oracle,
    /// never the fold's own logic.
    #[test]
    fn folded_container_copy_stays_tag_balanced() {
        let before = list_doc(20, 10, "old");
        let after = list_doc(20, 10, "new");
        let rows = diff_rows(&before, &after);
        let DiffRow::Changed {
            hunk_merged_html, ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        let folded = hunk_merged_html.as_ref().expect("folded copy");
        assert!(is_tag_balanced(folded), "{folded}");
    }

    /// Split renders the two tinted column fragments, not the merged copy, so
    /// the fold must reach them too — otherwise hunk mode folds inline and
    /// renders the whole container beside it.
    #[test]
    fn changed_container_folds_both_split_column_fragments() {
        let rows = diff_rows(&list_doc(20, 10, "old"), &list_doc(20, 10, "new"));
        let DiffRow::Changed {
            hunk_before_html,
            hunk_after_html,
            before_html,
            after_html,
            ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        assert_eq!(before_html.matches("<li").count(), 20);
        assert_eq!(after_html.matches("<li").count(), 20);

        let fb = hunk_before_html.as_ref().expect("folded before");
        let fa = hunk_after_html.as_ref().expect("folded after");
        // One-line items: a 3-line context window reaches 3 whole neighbours
        // each side of the change at item 10 (items 7-13, 7 total).
        assert_eq!(fb.matches("<li").count() - fold_note_count(fb), 7, "{fb}");
        assert_eq!(fa.matches("<li").count() - fold_note_count(fa), 7, "{fa}");
        // The changed leaf survives the fold. Its text is word-marked, so the
        // raw source string is split across tags — assert on the changed word,
        // which is what the reader is there to see.
        assert!(fb.contains("item 10 ") && fb.contains(">old<"), "{fb}");
        assert!(fa.contains("item 10 ") && fa.contains(">new<"), "{fa}");
        assert!(!fb.contains("item 6<"), "{fb}");
        assert!(is_tag_balanced(fb), "{fb}");
        assert!(is_tag_balanced(fa), "{fa}");
    }

    /// A pure insertion has no before-side leaf of its own, so the before
    /// column's keep set must anchor on the insertion point — or the fold drops
    /// the very context that shows what the new item sits between.
    #[test]
    fn inserted_leaf_keeps_its_neighbours_on_the_before_column() {
        let before = list_doc(20, 99, "");
        let mut items: Vec<String> = (0..20).map(|i| format!("- item {i}")).collect();
        items.insert(10, "- brand new".to_string());
        let after = items.join("\n");

        let rows = diff_rows(&before, &after);
        let DiffRow::Changed {
            hunk_before_html,
            hunk_after_html,
            ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        let fa = hunk_after_html.as_ref().expect("folded after");
        assert!(fa.contains("brand new"), "{fa}");
        let fb = hunk_before_html.as_ref().expect("folded before");
        // The before side has no inserted leaf; it keeps the items the new one
        // was placed between, so the reader sees where it landed.
        assert!(fb.contains("item 9") || fb.contains("item 10"), "{fb}");
        assert!(is_tag_balanced(fb), "{fb}");
    }

    /// The two columns fold against their OWN side's leaf indices. A deletion
    /// makes the sides diverge — the before list is longer, and its changed
    /// leaf sits at a higher index than anything on the after side — so a fold
    /// that read the after side's ranges for the before column would keep the
    /// wrong items. This is the test that pins the two sides apart.
    #[test]
    fn each_split_column_folds_against_its_own_side_indices() {
        // 20 items; the after side drops the first 5, so before-index 12 is
        // after-index 7. A column folding on the wrong side's range keeps the
        // wrong neighbours.
        let before: Vec<String> = (0..20).map(|i| format!("- item {i}")).collect();
        let mut after: Vec<String> = before[5..].to_vec();
        after[7] = "- item 12 edited".to_string();

        let rows = diff_rows(&before.join("\n"), &after.join("\n"));
        let DiffRow::Changed {
            hunk_before_html, ..
        } = rows
            .iter()
            .find(|r| matches!(r, DiffRow::Changed { .. }))
            .expect("the list is changed")
        else {
            unreachable!()
        };
        let fb = hunk_before_html.as_ref().expect("folded before");
        // The before column must keep the edited item's own neighbours, which
        // live at before-indices 11 and 13 — not the after side's 6 and 8.
        assert!(fb.contains("item 11"), "{fb}");
        assert!(fb.contains("item 13"), "{fb}");
        assert!(is_tag_balanced(fb), "{fb}");
    }

    /// A container whose leaves all compare EQUAL — a markup-only edit like
    /// unbolding a phrase, where the leaf signature is the visible text. The
    /// fold may run, because `markup_only_change` names the leaf that changed,
    /// but it must keep that leaf: a fold never empties a block, and never
    /// hides a leaf the unfolded copy marks as changed. Regression: it once
    /// hid every item and left an empty container.
    #[test]
    fn a_markup_only_fold_keeps_the_leaf_it_marked_as_changed() {
        let doc = |emphasis: &str| {
            let mut md = String::new();
            for i in 0..3 {
                if i == 2 {
                    let _ = writeln!(
                        md,
                        "{}. compare against {emphasis}the baseline{emphasis} first",
                        i + 1
                    );
                } else {
                    let _ = writeln!(md, "{}. plain step {i}", i + 1);
                }
            }
            md
        };
        let rows = diff_rows(&doc("**"), &doc(""));
        let DiffRow::Changed {
            merged_html,
            hunk_merged_html,
            ..
        } = rows
            .iter()
            .find(|r| matches!(r, DiffRow::Changed { .. }))
            .expect("the list is changed")
        else {
            unreachable!()
        };
        let full = merged_html.as_ref().expect("merged copy");
        assert!(
            full.contains("md-added"),
            "the unfolded copy marks the changed item: {full}"
        );
        assert_eq!(full.matches("<li").count(), 3, "every item: {full}");

        // Nothing outside the window: the full copy renders in both modes.
        let Some(folded) = hunk_merged_html else {
            return;
        };
        assert!(
            folded.contains("md-added"),
            "the fold kept the leaf the full copy marked: {folded}"
        );
        assert!(
            folded.contains("<li"),
            "the fold never empties a block that had content: {folded}"
        );
    }

    /// Nothing to fold: every leaf is within the window, so the row carries no
    /// folded copy and the frontend renders the full one in both modes.
    #[test]
    fn short_container_with_nothing_outside_the_window_carries_no_folded_copy() {
        let rows = diff_rows(&list_doc(3, 1, "old"), &list_doc(3, 1, "new"));
        let DiffRow::Changed {
            hunk_merged_html, ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        assert!(hunk_merged_html.is_none(), "{rows:?}");
    }

    /// A changed PARAGRAPH is one unit of prose with no inner structure: it
    /// must never grow a folded copy, or hunk mode would hide half a sentence.
    #[test]
    fn changed_single_leaf_block_carries_no_folded_copy() {
        let rows = diff_rows("the quick fox", "the slow fox");
        let DiffRow::Changed {
            hunk_merged_html, ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        assert!(hunk_merged_html.is_none(), "{rows:?}");
    }

    /// A changed table folds by row, and its `<thead>`/`<tbody>` skeleton must
    /// survive: dropping a `<tr>` is not the same as dropping its section.
    #[test]
    fn changed_table_folds_by_row_and_keeps_its_sections() {
        let table = |changed_at: usize, text: &str| {
            let mut md = String::from("| a | b |\n| --- | --- |\n");
            for i in 0..20 {
                if i == changed_at {
                    let _ = writeln!(md, "| r{i} | {text} |");
                } else {
                    let _ = writeln!(md, "| r{i} | v |");
                }
            }
            md
        };
        let rows = diff_rows(&table(10, "old"), &table(10, "new"));
        let DiffRow::Changed {
            hunk_merged_html, ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        let folded = hunk_merged_html.as_ref().expect("folded copy");
        assert!(folded.contains("<thead>"), "{folded}");
        assert!(folded.contains("<tbody>"), "{folded}");
        assert!(folded.contains("r10"), "{folded}");
        assert!(!folded.contains("r0<"), "{folded}");
        assert!(is_tag_balanced(folded), "{folded}");
    }

    /// TRUNK-93's reported case, reduced to its shape: a rules document whose
    /// body is one long list, with a single item edited. Before the fold this
    /// shipped every item to hunk mode.
    #[test]
    fn a_long_rules_list_with_one_edited_item_folds_to_that_item_and_its_neighbours() {
        let doc = |text: &str| {
            let mut md = String::from("# Rules\n\n");
            for i in 0..17 {
                let _ = writeln!(
                    md,
                    "- rule {i}: a long paragraph of prose about the pipeline stage,\n  wrapping onto a second line for realism{}",
                    if i == 2 { text } else { "" }
                );
            }
            md
        };
        let rows = diff_rows(&doc(" and the old clause"), &doc(" and the new clause"));
        let list = rows
            .iter()
            .find(|r| matches!(r, DiffRow::Changed { .. }))
            .expect("the list is the changed row");
        let DiffRow::Changed {
            merged_html,
            hunk_merged_html,
            ..
        } = list
        else {
            unreachable!()
        };
        assert_eq!(
            merged_html
                .as_ref()
                .expect("full copy")
                .matches("<li")
                .count(),
            17,
            "full mode still shows every rule"
        );
        let folded = hunk_merged_html.as_ref().expect("folded copy");
        // Each item is two lines. Item 2 changes; within a 3-line window that
        // reaches items 1 and 3 (distance 1) and item 4 (distance 3, its
        // nearest line is one past the changed item's shorter, unedited
        // siblings), but not item 0 (distance 4) — asymmetric because the
        // edited item's appended clause pushes every later item's lines down.
        // Item 0 alone is one gap above; items 5-16 are the gap below.
        assert_eq!(
            folded.matches("<li").count() - fold_note_count(folded),
            4,
            "{folded}"
        );
        // The merge splits the changed word out into its own <ins>, so the
        // source phrase never appears whole — assert on the word itself.
        assert!(folded.contains(">new</ins>"), "{folded}");
        assert_eq!(fold_note_count(folded), 2, "{folded}");
    }

    /// The gate's own subject: a row the reader cannot tell from unchanged
    /// content must be reported. Exercised here on the shape that shipped —
    /// a rewrap, whose two sides render the same words — with the declaration
    /// removed, which is exactly the state the defect was in.
    #[test]
    fn illegible_rows_reports_a_changed_row_the_reader_cannot_see() {
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "<p>one two three</p>".into(),
            after_html: "<p>one two three</p>".into(),
            merged_html: Some("<p>one two three</p>".into()),
            hunk_merged_html: None,
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: false,
            renders_identically: false,
            after_start: 1,
            after_end: 1,
        }];
        let found = illegible_rows(&rows);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, 0, "reports the row index: {found:?}");
    }

    /// Each of the four ways a row earns its place on screen clears the gate.
    /// Table-driven because the invariant is a disjunction: any one suffices,
    /// and a regression that drops one arm must fail here.
    #[test]
    fn illegible_rows_accepts_every_legible_shape() {
        let base = |merged: Option<&str>, before: &str, after: &str, tints: bool, ident: bool| {
            vec![DiffRow::Changed {
                before_span: [1, 1],
                before_html: before.into(),
                after_html: after.into(),
                merged_html: merged.map(str::to_string),
                hunk_merged_html: None,
                hunk_before_html: None,
                hunk_after_html: None,
                has_tints: tints,
                renders_identically: ident,
                after_start: 1,
                after_end: 1,
            }]
        };
        let cases: Vec<(&str, Vec<DiffRow>)> = vec![
            (
                "a word mark",
                base(
                    Some(
                        "<p>one <del class=\"md-word-delete\">a</del><ins class=\"md-word-add\">b</ins></p>",
                    ),
                    "<p>one <del class=\"md-word-delete\">a</del></p>",
                    "<p>one <ins class=\"md-word-add\">b</ins></p>",
                    false,
                    false,
                ),
            ),
            (
                "a leaf tint",
                base(
                    Some("<ul><li class=\"md-added\">x</li></ul>"),
                    "<ul></ul>",
                    "<ul><li class=\"md-added\">x</li></ul>",
                    true,
                    false,
                ),
            ),
            (
                "a renders-identically declaration",
                base(
                    Some("<p>same</p>"),
                    "<p>same</p>",
                    "<p>same</p>",
                    false,
                    true,
                ),
            ),
            (
                "a before/after pair whose sides differ",
                base(None, "<p>old text</p>", "<p>new text</p>", false, false),
            ),
            (
                "a reflow whose merged copy marked its moved line break",
                base(
                    Some(
                        "<p>one <del class=\"md-word-delete\">two </del><ins class=\"md-word-add\"> two</ins> three</p>",
                    ),
                    "<p>one two\nthree</p>",
                    "<p>one\ntwo three</p>",
                    false,
                    true,
                ),
            ),
        ];
        for (name, rows) in cases {
            assert!(
                illegible_rows(&rows).is_empty(),
                "{name} should read as legible: {:?}",
                illegible_rows(&rows)
            );
        }
    }

    /// A before/after pair is legible only because the reader sees two copies
    /// and can compare them. When both copies render the same words there is
    /// nothing to compare, and the pair proves nothing — the markup-only edit
    /// inside a container is exactly this shape (TRUNK-101). Without this
    /// test, `pair_differs` could ignore the text entirely and stay green.
    #[test]
    fn illegible_rows_rejects_a_before_after_pair_whose_sides_read_the_same() {
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "<ul><li><strong>x</strong> item</li></ul>".into(),
            after_html: "<ul><li>x item</li></ul>".into(),
            merged_html: None,
            hunk_merged_html: None,
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: false,
            renders_identically: false,
            after_start: 1,
            after_end: 1,
        }];
        let found = illegible_rows(&rows);
        assert_eq!(
            found.len(),
            1,
            "two copies reading the same words tell the reader nothing: {found:?}"
        );
    }

    /// A fold must never leave the reader with an empty block where the
    /// unfolded copy had content — yesterday's defect, as an invariant.
    #[test]
    fn a_folded_list_keeps_the_item_whose_only_edit_was_markup() {
        // Hunk mode is the default view. A 20-item list with one text edit and
        // one markup-only edit folds; the markup-only item sits outside the
        // window, and the fold used to drop it and every trace of the change.
        let doc = |bold: bool, item2: &str| {
            (0..20)
                .map(|i| match i {
                    18 if bold => "- **flagged** item 18".to_string(),
                    18 => "- flagged item 18".to_string(),
                    2 => format!("- {item2}"),
                    _ => format!("- item {i}"),
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let rows = diff_rows(&doc(true, "item 2"), &doc(false, "item 2 CHANGED"));

        assert!(illegible_rows(&rows).is_empty(), "{rows:?}");
        let DiffRow::Changed {
            hunk_merged_html, ..
        } = &rows[0]
        else {
            panic!("one changed list: {rows:?}");
        };
        let folded = hunk_merged_html.as_deref().expect("the long list folds");
        assert!(
            folded.contains("flagged"),
            "the fold keeps the markup-only item: {folded}"
        );
        assert!(
            folded.contains("md-added\">flagged"),
            "and keeps its tint: {folded}"
        );
    }

    /// `leaves_to_keep` must widen by SOURCE-LINE distance to a changed line,
    /// not by a fixed number of neighbouring leaves. Three one-line items: only
    /// the last changes. By leaf index, item 0 sits two leaves away and the old
    /// `LEAF_CONTEXT` radius of 1 would drop it — but at 3 lines apart it is
    /// well inside a 3-line context window, so a fold reading source lines must
    /// keep it.
    #[test]
    fn a_fold_keeps_a_leaf_within_the_line_context_window_even_several_leaves_away() {
        let before = "- item 0\n- item 1\n- item 2\n";
        let after = "- item 0\n- item 1\n- item 2 changed\n";
        let rows = diff_rows(before, after);
        let DiffRow::Changed {
            hunk_merged_html, ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        // Nothing to fold at all in this short list — every leaf sits inside
        // the window — so the row carries no folded copy and the frontend
        // shows the full merged copy in hunk mode too.
        assert!(
            hunk_merged_html.is_none(),
            "every leaf is within 3 source lines of the change: {rows:?}"
        );
    }

    #[test]
    fn illegible_rows_reports_a_pair_with_one_blank_side() {
        // A blank side is the content missing, not a difference to read. The
        // text comparison alone called this "the sides visibly differ".
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "<blockquote><ul><li>one</li></ul></blockquote>".into(),
            after_html: String::new(),
            merged_html: None,
            hunk_merged_html: None,
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: false,
            renders_identically: false,
            after_start: 1,
            after_end: 1,
        }];

        assert_eq!(illegible_rows(&rows).len(), 1, "{rows:?}");
    }

    /// The split view has no merged copy to fall back on. The pair IS what it
    /// shows, so a row the merge marked while its columns stayed plain reaches
    /// that reader as two washed blocks to compare word by word.
    #[test]
    fn illegible_rows_reports_a_marked_merge_whose_columns_are_plain() {
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "<p>one a</p>".into(),
            after_html: "<p>one b</p>".into(),
            merged_html: Some(
                "<p>one <del class=\"md-word-delete\">a</del><ins class=\"md-word-add\">b</ins></p>"
                    .into(),
            ),
            hunk_merged_html: None,
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: false,
            renders_identically: false,
            after_start: 1,
            after_end: 1,
        }];

        let found = illegible_rows(&rows);

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.contains("split columns"), "{found:?}");
    }

    #[test]
    fn illegible_rows_reports_a_fold_that_hid_the_only_mark() {
        // Hunk mode is the default view, so a fold that drops every mark shows
        // the reader the unfixed defect while the unfolded copy looks correct.
        // The emptiness check does not catch it: the fold still has content.
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "<ul><li>b</li></ul>".into(),
            after_html: "<ul><li class=\"md-added\">a</li><li>b</li></ul>".into(),
            merged_html: Some("<ul><li class=\"md-added\">a</li><li>b</li></ul>".into()),
            hunk_merged_html: Some("<ul><li>b</li></ul>".into()),
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: true,
            renders_identically: false,
            after_start: 1,
            after_end: 2,
        }];

        let found = illegible_rows(&rows);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.contains("fold hid"), "{found:?}");
    }

    #[test]
    fn illegible_rows_reports_a_fold_that_emptied_its_block() {
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "<ol><li>a</li></ol>".into(),
            after_html: "<ol><li>a</li></ol>".into(),
            merged_html: Some("<ol><li>a</li><li>b</li></ol>".into()),
            hunk_merged_html: Some("<ol>\n\n</ol>".into()),
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: true,
            renders_identically: false,
            after_start: 1,
            after_end: 2,
        }];
        let found = illegible_rows(&rows);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.contains("fold"), "{found:?}");
    }

    /// A fold that dropped every real leaf still leaves its own gap-note
    /// element behind (TRUNK-144.4), and that note's text must not count as
    /// content: the gate exists to catch an empty container, and a note
    /// reading "N items hidden" is exactly what an emptied block looks like.
    #[test]
    fn illegible_rows_reports_a_fold_that_emptied_its_block_leaving_only_a_note() {
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "<ol><li>a</li></ol>".into(),
            after_html: "<ol><li>a</li></ol>".into(),
            merged_html: Some("<ol><li>a</li><li>b</li></ol>".into()),
            hunk_merged_html: Some(
                "<ol><li class=\"rendered-fold-note\">2 items hidden</li></ol>".into(),
            ),
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: true,
            renders_identically: false,
            after_start: 1,
            after_end: 2,
        }];
        let found = illegible_rows(&rows);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].1.contains("fold"), "{found:?}");
    }

    /// The gate over the fixture corpus: every markdown scenario in the
    /// `02-diff-scenarios` case diffed through the real pipeline, asserting
    /// that a reader can see what changed in each.
    ///
    /// Scenarios are matched by commit SUBJECT, never by OID. The corpus is
    /// generated (`just fixtures 02-diff-scenarios`) and re-pinning its dates
    /// moves every hash while leaving content byte-identical, so an ID-keyed
    /// gate would go red on an unrelated generator edit.
    ///
    /// Skips when the corpus is absent — a fresh clone has not built it — and
    /// says so, because a silent skip is a gate that quietly stops gating.
    #[test]
    fn every_fixture_scenario_renders_legibly() {
        let Some(repo) = fixture_repo() else {
            eprintln!(
                "SKIP: fixture corpus absent. Build it with \
                 `just fixtures 02-diff-scenarios`"
            );
            return;
        };

        let scenarios = markdown_scenarios(&repo);
        assert!(
            scenarios.len() >= 14,
            "expected the 14 markdown scenarios, found {}: has the corpus changed?",
            scenarios.len()
        );

        let mut failures = Vec::new();
        let mut known_seen: Vec<(&str, &str)> = Vec::new();
        for (subject, path, before, after) in &scenarios {
            let diff = diff_markdown_blocks(
                before,
                after,
                "/r",
                path,
                None,
                &RevSpec::Head,
                &RevSpec::WorkingTree,
                false,
                DEFAULT_CONTEXT_LINES,
            );
            for (row, why) in illegible_rows(&diff.rows) {
                // Match on the scenario AND the kind of violation. Suppressing
                // every violation of a listed scenario would let a NEW defect
                // hide behind an old one — which it did, the first time this
                // was written.
                let kind = violation_kind(&why);
                match KNOWN_ILLEGIBLE
                    .iter()
                    .find(|(s, k)| *s == subject && *k == kind)
                {
                    Some((s, k)) => known_seen.push((*s, *k)),
                    None => failures.push(format!("  {subject} [{path}] row {row}: {why}")),
                }
            }
        }

        assert!(
            failures.is_empty(),
            "scenarios whose rendered diff tells the reader nothing:\n{}",
            failures.join("\n")
        );

        // An entry that stops firing has been fixed; drop it from the list in
        // the same change, or the gate silently stops guarding that scenario.
        for known in KNOWN_ILLEGIBLE {
            assert!(
                known_seen.contains(known),
                "{} no longer violates the invariant ({}) — remove it from \
                 KNOWN_ILLEGIBLE so the gate holds it",
                known.0,
                known.1
            );
        }
    }

    /// Which rule a violation broke, so the known list can name a specific
    /// defect rather than excusing a whole scenario.
    fn violation_kind(why: &str) -> &'static str {
        if why.contains("emptied") {
            "fold-emptied"
        } else if why.contains("fold hid") {
            "fold-hid-the-mark"
        } else if why.contains("split columns") {
            "split-unmarked"
        } else if why.contains("column is empty") {
            "empty-column"
        } else {
            "unmarked"
        }
    }

    /// `(scenario subject, violation kind)` pairs that fail the legibility
    /// invariant today, each with an open card. The gate fails on any
    /// violation NOT listed here — including a different violation of a listed
    /// scenario — and fails again when a listed one starts passing, so the
    /// list can only shrink.
    ///
    /// Empty: every scenario in the corpus renders legibly. An entry added here
    /// names its card and the specific violation, never just the scenario.
    const KNOWN_ILLEGIBLE: &[(&str, &str)] = &[];

    /// The built fixture repository under the repository root's `repos/`, or
    /// `None` when it has not been built.
    fn fixture_repo() -> Option<PathBuf> {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()?
            .join("repos/diff-scenarios");
        repo.join(".git").exists().then_some(repo)
    }

    /// Every `md:` scenario as `(subject, path, before, after)`: the file the
    /// commit touched, at its parent and at itself.
    fn markdown_scenarios(repo: &Path) -> Vec<(String, String, String, String)> {
        let git = |args: &[&str]| -> String {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(repo)
                .args(args)
                .output()
                .expect("git runs");
            String::from_utf8_lossy(&out.stdout).to_string()
        };

        let mut out = Vec::new();
        for line in git(&["log", "--format=%H %s", "--reverse"]).lines() {
            let Some((oid, subject)) = line.split_once(' ') else {
                continue;
            };
            if !subject.starts_with("md: ") {
                continue;
            }
            for path in git(&["diff-tree", "--no-commit-id", "--name-only", "-r", oid])
                .lines()
                .filter(|p| {
                    std::path::Path::new(p)
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("md"))
                })
            {
                let before = git(&["show", &format!("{oid}^:{path}")]);
                let after = git(&["show", &format!("{oid}:{path}")]);
                out.push((subject.to_string(), path.to_string(), before, after));
            }
        }
        out
    }

    /// Independent oracle for "the fragment's tags nest correctly" — deliberately
    /// not `html_token_merge`'s own self-check, so a merge test never certifies
    /// balance with the same code it is exercising.
    fn is_tag_balanced(html: &str) -> bool {
        let mut stack: Vec<String> = Vec::new();
        let mut rest = html;
        while let Some(open) = rest.find('<') {
            rest = &rest[open..];
            let Some(close) = rest.find('>') else {
                return false;
            };
            let tag = &rest[..=close];
            rest = &rest[close + 1..];
            let inner = tag.trim_start_matches('<').trim_end_matches('>');
            if inner.ends_with('/') || inner.starts_with('!') {
                continue;
            }
            let name: String = inner
                .trim_start_matches('/')
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect::<String>()
                .to_ascii_lowercase();
            if VOID_TAGS.contains(&name.as_str()) {
                continue;
            }
            if inner.starts_with('/') {
                match stack.pop() {
                    Some(open_name) if open_name == name => {}
                    _ => return false,
                }
            } else {
                stack.push(name);
            }
        }
        stack.is_empty()
    }

    #[test]
    fn merge_plain_prose_wraps_only_changed_words() {
        let merged = html_token_merge("the quick brown fox", "the slow brown fox")
            .expect("a small word change merges, not None");
        assert!(
            merged.contains(r#"<del class="md-word-delete">quick</del>"#),
            "removed word wrapped in md-word-delete: {merged}"
        );
        assert!(
            merged.contains(r#"<ins class="md-word-add">slow</ins>"#),
            "added word wrapped in md-word-add: {merged}"
        );
        assert!(is_tag_balanced(&merged), "output is tag-balanced: {merged}");
        assert!(
            !merged.contains("md-word-delete\">brown") && !merged.contains("md-word-add\">brown"),
            "unchanged words are not wrapped in any diff marker: {merged}"
        );
    }

    // The dotfiles 1787ba8 repro: the equal spaces between rewritten words
    // anchored the unit diff, shattering one sentence rewrite into
    // single-word del/ins pairs jammed back to back ("workreply",
    // "getsstates"). Change runs coalesce across whitespace-only equal runs
    // into one del and one ins per rewritten region.
    #[test]
    fn a_sentence_rewrite_merges_into_one_del_and_one_ins_run() {
        let merged = html_token_merge(
            "<p>A question about the state of work gets the position now, never the story of how it got there. What blocks it, the one thing worth doing, what the rest waits on, one question if one is open. Sessions of investigation collapse into one clause or stay on the card. Retelling the card is the failure this style exists to stop.</p>",
            "<p>Every reply states the position now, never the story of how it got there. Asked about the state of work: what blocks it, the one thing worth doing, what the rest waits on, one question if one is open. Sessions of investigation collapse into one clause or stay on the card. A check that cleared, a risk that didn't materialize, and a mistake you caught and undid are the transcript's business: together they get one clause, however much of the work they took. Retelling the record to prove the work happened is the failure this style exists to stop.</p>",
        )
        .expect("the repro paragraph merges, not None");

        assert!(
            merged.contains(
                r#"<del class="md-word-delete">A question about the state of work gets</del> <ins class="md-word-add">Every reply states</ins>"#
            ),
            "the rewritten sentence opening is one del run and one ins run: {merged}"
        );
        assert!(is_tag_balanced(&merged), "output is tag-balanced: {merged}");
    }

    #[test]
    fn struck_text_never_jams_against_inserted_text() {
        let merged = html_token_merge(
            "<p>Retelling the card is the failure this style exists to stop, every single time.</p>",
            "<p>Retelling the record to prove the work happened is the failure this style exists to stop, every single time.</p>",
        )
        .expect("a one-word replacement merges, not None");

        assert!(
            !merged.contains("</del><ins"),
            "a del run is separated from the ins run that follows it: {merged}"
        );
    }

    // The separator space is a prose affordance; inside <pre> whitespace is
    // preserved, so an injected space would corrupt the displayed code.
    #[test]
    fn no_space_is_fabricated_inside_a_preformatted_block() {
        let merged = html_token_merge(
            "<li><p>compute the total</p>\n<pre><code>let x = one();\n</code></pre>\n</li>",
            "<li><p>compute the total</p>\n<pre><code>let x = uno();\n</code></pre>\n</li>",
        )
        .expect("a one-word code change inside a list item merges, not None");

        assert!(
            merged.contains(
                r#"<del class="md-word-delete"><code>one();</code></del><ins class="md-word-add"><code>uno();</code></ins>"#
            ),
            "del and ins sit adjacent inside pre, no fabricated space: {merged}"
        );
    }

    #[test]
    fn identical_documents_yield_all_unchanged_rows() {
        let md = "# Title\n\nfirst para\n\nsecond para";
        let rows = diff_rows(md, md);
        assert_eq!(rows.len(), 3, "one row per top-level block: {rows:?}");
        assert!(
            rows.iter().all(|r| matches!(r, DiffRow::Unchanged { .. })),
            "all rows unchanged: {rows:?}"
        );
    }

    #[test]
    fn large_and_adversarial_input_terminates_without_panic() {
        let mut before = String::new();
        let mut after = String::new();
        for i in 0..2000 {
            let _ = writeln!(before, "paragraph number {i}\n");
            let _ = writeln!(after, "paragraph number {}\n", i + 1);
        }
        // deeply nested quote + a ```markdown fence (the historically pathological
        // grammar): both must stay bounded via the grammar-refusal guard.
        after.push_str("> > > > > > > > deep\n\n```markdown\n**b** `c` mix\n```\n");
        let rows = diff_rows(&before, &after);
        assert!(!rows.is_empty(), "returns without hanging or panicking");
    }

    #[test]
    fn diff_cache_key_only_for_commit_pairs() {
        let commit = |oid: &str| RevSpec::Commit {
            oid: oid.to_string(),
        };
        assert!(
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                None,
                &commit("aaa"),
                &commit("bbb"),
                false,
                3
            )
            .is_some(),
            "commit-vs-commit is cacheable"
        );
        assert!(
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                None,
                &RevSpec::Head,
                &commit("bbb"),
                false,
                3
            )
            .is_none(),
            "a HEAD side is not cacheable"
        );
        assert!(
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                None,
                &commit("aaa"),
                &RevSpec::WorkingTree,
                false,
                3
            )
            .is_none(),
            "a working-tree side is not cacheable"
        );
    }

    #[test]
    fn diff_cache_key_separates_whitespace_modes() {
        // Same commit pair, different flag → different entries; a shared key
        // would serve rows computed under the other whitespace mode.
        let commit = |oid: &str| RevSpec::Commit {
            oid: oid.to_string(),
        };
        assert_ne!(
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                None,
                &commit("aaa"),
                &commit("bbb"),
                false,
                3
            ),
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                None,
                &commit("aaa"),
                &commit("bbb"),
                true,
                3
            ),
        );
    }

    #[test]
    fn diff_cache_key_separates_context_lines() {
        // Different context, same everything else → different entries; a
        // shared key would serve a fold computed under the old context value.
        let commit = |oid: &str| RevSpec::Commit {
            oid: oid.to_string(),
        };
        assert_ne!(
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                None,
                &commit("aaa"),
                &commit("bbb"),
                false,
                1
            ),
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                None,
                &commit("aaa"),
                &commit("bbb"),
                false,
                3
            ),
        );
    }

    #[test]
    fn absent_side_renders_all_added_or_all_removed() {
        let dir = TempDir::new().unwrap();
        let repo = git2::Repository::init(dir.path()).unwrap();
        fs::write(dir.path().join("other.md"), b"x").unwrap();
        {
            let mut idx = repo.index().unwrap();
            idx.add_path(Path::new("other.md")).unwrap();
            idx.write().unwrap();
            let tree = repo.find_tree(idx.write_tree().unwrap()).unwrap();
            let s = sig();
            repo.commit(Some("HEAD"), &s, &s, "init", &tree, &[])
                .unwrap();
        }
        // new.md exists only in the working tree — absent at HEAD.
        fs::write(dir.path().join("new.md"), b"# added\n\nbody para").unwrap();

        let state_map = OpenRepos::from_iter([(
            dir.path().to_string_lossy().to_string(),
            dir.path().to_path_buf(),
        )]);
        let repo_str = dir.path().to_string_lossy().to_string();

        let added = render_markdown_diff_from_state(
            &repo_str,
            &repo_str,
            "new.md",
            None,
            &RevSpec::Head,
            &RevSpec::WorkingTree,
            false,
            3,
            &state_map,
        )
        .unwrap()
        .rows;
        assert!(
            !added.is_empty() && added.iter().all(|r| matches!(r, DiffRow::Added { .. })),
            "absent before → every block added: {added:?}"
        );

        let removed = render_markdown_diff_from_state(
            &repo_str,
            &repo_str,
            "new.md",
            None,
            &RevSpec::WorkingTree,
            &RevSpec::Head,
            false,
            3,
            &state_map,
        )
        .unwrap()
        .rows;
        assert!(
            !removed.is_empty() && removed.iter().all(|r| matches!(r, DiffRow::Removed { .. })),
            "absent after → every block removed: {removed:?}"
        );
    }

    #[test]
    fn staged_diff_before_the_first_commit_renders_every_block_added() {
        let dir = TempDir::new().unwrap();
        let repo = git2::Repository::init(dir.path()).unwrap();
        fs::write(dir.path().join("new.md"), b"# added\n\nbody para").unwrap();
        {
            let mut idx = repo.index().unwrap();
            idx.add_path(Path::new("new.md")).unwrap();
            idx.write().unwrap();
        }
        let state_map = OpenRepos::from_iter([(
            dir.path().to_string_lossy().to_string(),
            dir.path().to_path_buf(),
        )]);

        let rows = render_markdown_diff_from_state(
            &dir.path().to_string_lossy(),
            &dir.path().to_string_lossy(),
            "new.md",
            None,
            &RevSpec::Head,
            &RevSpec::Index,
            false,
            3,
            &state_map,
        )
        .expect("an unborn HEAD is an absent before side, not a failure")
        .rows;

        assert!(
            !rows.is_empty() && rows.iter().all(|r| matches!(r, DiffRow::Added { .. })),
            "unborn HEAD → every block added: {rows:?}"
        );
    }

    /// The whole command path, not just the block diff: an image-only paragraph
    /// must reach the split columns as an `<img>` pointing at the asset URL the
    /// protocol handler serves, on both sides of the diff.
    #[test]
    fn an_image_only_block_reaches_both_split_columns_as_an_image() {
        let dir = TempDir::new().unwrap();
        let repo = git2::Repository::init(dir.path()).unwrap();
        let commit = |repo: &git2::Repository, body: &str, parents: &[git2::Oid]| {
            fs::write(dir.path().join("page.md"), body).unwrap();
            let mut index = repo.index().unwrap();
            index.add_path(Path::new("page.md")).unwrap();
            index.write().unwrap();
            let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
            let s = sig();
            let parents: Vec<git2::Commit> = parents
                .iter()
                .map(|p| repo.find_commit(*p).unwrap())
                .collect();
            let refs: Vec<&git2::Commit> = parents.iter().collect();
            repo.commit(Some("HEAD"), &s, &s, "c", &tree, &refs)
                .unwrap()
        };
        let before = commit(&repo, "# T\n\n![first](one.svg)\n", &[]);
        let after = commit(&repo, "# T\n\n![second](two.svg)\n", &[before]);
        let repo_str = dir.path().to_string_lossy().to_string();
        let state_map = OpenRepos::from_iter([(repo_str.clone(), dir.path().to_path_buf())]);

        let rows = render_markdown_diff_from_state(
            &repo_str,
            &repo_str,
            "page.md",
            None,
            &RevSpec::Commit {
                oid: before.to_string(),
            },
            &RevSpec::Commit {
                oid: after.to_string(),
            },
            false,
            3,
            &state_map,
        )
        .unwrap()
        .rows;

        let DiffRow::Changed {
            before_html,
            after_html,
            ..
        } = rows
            .iter()
            .find(|r| matches!(r, DiffRow::Changed { .. }))
            .unwrap_or_else(|| panic!("the image block changed: {rows:?}"))
        else {
            unreachable!()
        };
        assert!(
            before_html.contains("<img") && before_html.contains("one.svg"),
            "the before column renders the old image: {before_html}"
        );
        assert!(
            after_html.contains("<img") && after_html.contains("two.svg"),
            "the after column renders the new image: {after_html}"
        );
    }

    #[test]
    fn index_to_workdir_diff_shows_only_the_unstaged_edit() {
        // B1: the unstaged preview's base is the INDEX, so a partially staged
        // file diffs "staged"→"workdir". Any fallback to HEAD would re-show the
        // already-staged edit ("committed"→…) as if it were unstaged.
        let (dir, _repo, _oid) = with_three_revs();
        let state_map = OpenRepos::from_iter([(
            dir.path().to_string_lossy().to_string(),
            dir.path().to_path_buf(),
        )]);
        let repo_str = dir.path().to_string_lossy().to_string();

        let rows = render_markdown_diff_from_state(
            &repo_str,
            &repo_str,
            "doc.md",
            None,
            &RevSpec::Index,
            &RevSpec::WorkingTree,
            false,
            3,
            &state_map,
        )
        .unwrap()
        .rows;

        let dump = rows.iter().fold(String::new(), |mut out, r| {
            let _ = write!(out, "{r:?}");
            out
        });
        assert!(
            dump.contains("staged") && dump.contains("workdir"),
            "diffs the index content against the working tree: {dump}"
        );
        assert!(
            !dump.contains("committed"),
            "the committed (HEAD) content must not appear: {dump}"
        );
    }

    #[test]
    fn empty_before_rev_renders_all_added_even_when_head_has_the_file() {
        // B2: a root commit has no parent — its before side must be absent, not
        // HEAD. `doc.md` exists at HEAD here, so any fallback to HEAD would
        // produce Unchanged/Changed rows instead of a pure all-added diff.
        let (dir, _repo, _oid) = with_three_revs();
        let state_map = OpenRepos::from_iter([(
            dir.path().to_string_lossy().to_string(),
            dir.path().to_path_buf(),
        )]);
        let repo_str = dir.path().to_string_lossy().to_string();

        let rows = render_markdown_diff_from_state(
            &repo_str,
            &repo_str,
            "doc.md",
            None,
            &RevSpec::Empty,
            &RevSpec::WorkingTree,
            false,
            3,
            &state_map,
        )
        .unwrap()
        .rows;

        assert!(
            !rows.is_empty() && rows.iter().all(|r| matches!(r, DiffRow::Added { .. })),
            "an Empty before side is absent, never HEAD: {rows:?}"
        );
    }

    /// Repo whose first commit holds `old.md` and whose second renames it to
    /// `new.md`, editing the third paragraph when `edit` is set. Returns the
    /// two commit oids.
    fn renamed_markdown_repo(edit: bool) -> (TempDir, git2::Oid, git2::Oid) {
        let dir = TempDir::new().unwrap();
        let repo = git2::Repository::init(dir.path()).unwrap();
        let body = "# Title\n\nfirst paragraph\n\nsecond paragraph\n\nthird paragraph\n";
        fs::write(dir.path().join("old.md"), body).unwrap();
        let first = {
            let mut idx = repo.index().unwrap();
            idx.add_path(Path::new("old.md")).unwrap();
            idx.write().unwrap();
            let tree = repo.find_tree(idx.write_tree().unwrap()).unwrap();
            let s = sig();
            repo.commit(Some("HEAD"), &s, &s, "a", &tree, &[]).unwrap()
        };

        fs::remove_file(dir.path().join("old.md")).unwrap();
        let renamed = if edit {
            body.replace("third", "changed third")
        } else {
            body.to_string()
        };
        fs::write(dir.path().join("new.md"), renamed).unwrap();
        let second = {
            let mut idx = repo.index().unwrap();
            idx.remove_path(Path::new("old.md")).unwrap();
            idx.add_path(Path::new("new.md")).unwrap();
            idx.write().unwrap();
            let tree = repo.find_tree(idx.write_tree().unwrap()).unwrap();
            let parent = repo.find_commit(first).unwrap();
            let s = sig();
            repo.commit(Some("HEAD"), &s, &s, "b", &tree, &[&parent])
                .unwrap()
        };
        (dir, first, second)
    }

    #[test]
    fn renamed_and_edited_file_keeps_its_unchanged_blocks() {
        let (dir, first, second) = renamed_markdown_repo(true);
        let repo_str = dir.path().to_string_lossy().to_string();
        let state_map = OpenRepos::from_iter([(repo_str.clone(), dir.path().to_path_buf())]);

        let rows = render_markdown_diff_from_state(
            &repo_str,
            &repo_str,
            "new.md",
            Some("old.md"),
            &RevSpec::Commit {
                oid: first.to_string(),
            },
            &RevSpec::Commit {
                oid: second.to_string(),
            },
            false,
            3,
            &state_map,
        )
        .unwrap()
        .rows;

        assert_eq!(kinds(&rows), "UUUC");
    }

    #[test]
    fn pure_rename_renders_every_block_unchanged() {
        let (dir, first, second) = renamed_markdown_repo(false);
        let repo_str = dir.path().to_string_lossy().to_string();
        let state_map = OpenRepos::from_iter([(repo_str.clone(), dir.path().to_path_buf())]);

        let rows = render_markdown_diff_from_state(
            &repo_str,
            &repo_str,
            "new.md",
            Some("old.md"),
            &RevSpec::Commit {
                oid: first.to_string(),
            },
            &RevSpec::Commit {
                oid: second.to_string(),
            },
            false,
            3,
            &state_map,
        )
        .unwrap()
        .rows;

        assert_eq!(kinds(&rows), "UUUU");
    }

    #[test]
    fn staged_rename_reads_the_before_side_from_head_by_the_old_path() {
        let dir = TempDir::new().unwrap();
        let repo = git2::Repository::init(dir.path()).unwrap();
        let body = "# Title\n\nfirst paragraph\n\nsecond paragraph\n";
        fs::write(dir.path().join("old.md"), body).unwrap();
        {
            let mut idx = repo.index().unwrap();
            idx.add_path(Path::new("old.md")).unwrap();
            idx.write().unwrap();
            let tree = repo.find_tree(idx.write_tree().unwrap()).unwrap();
            let s = sig();
            repo.commit(Some("HEAD"), &s, &s, "a", &tree, &[]).unwrap();
        }
        fs::remove_file(dir.path().join("old.md")).unwrap();
        fs::write(
            dir.path().join("new.md"),
            body.replace("second", "edited second"),
        )
        .unwrap();
        {
            let mut idx = repo.index().unwrap();
            idx.remove_path(Path::new("old.md")).unwrap();
            idx.add_path(Path::new("new.md")).unwrap();
            idx.write().unwrap();
        }
        let repo_str = dir.path().to_string_lossy().to_string();
        let state_map = OpenRepos::from_iter([(repo_str.clone(), dir.path().to_path_buf())]);

        let rows = render_markdown_diff_from_state(
            &repo_str,
            &repo_str,
            "new.md",
            Some("old.md"),
            &RevSpec::Head,
            &RevSpec::Index,
            false,
            3,
            &state_map,
        )
        .unwrap()
        .rows;

        assert_eq!(kinds(&rows), "UUC");
    }

    #[test]
    fn before_side_images_resolve_against_the_old_path() {
        let before = "the logo ![logo](img/logo.png)\n";
        let after = "the new logo ![logo](img/logo.png)\n";

        let rows = diff_markdown_blocks(
            before,
            after,
            "/r",
            "new/doc.md",
            Some("old/doc.md"),
            &RevSpec::Head,
            &RevSpec::Index,
            false,
            DEFAULT_CONTEXT_LINES,
        )
        .rows;

        let DiffRow::Changed {
            before_html,
            after_html,
            ..
        } = &rows[0]
        else {
            panic!("an edited image paragraph is a changed row: {rows:?}");
        };
        assert!(
            before_html.contains("path=old%2Fimg%2Flogo.png"),
            "before side resolves against the old path: {before_html}"
        );
        assert!(
            after_html.contains("path=new%2Fimg%2Flogo.png"),
            "after side resolves against the new path: {after_html}"
        );
    }

    #[test]
    fn an_untouched_image_survives_a_directory_crossing_rename_unmarked() {
        let before = "a para with ![logo](img/logo.png) here\n";
        let after = "a para with ![logo](img/logo.png) HERE\n";

        let rows = diff_markdown_blocks(
            before,
            after,
            "/r",
            "b/doc.md",
            Some("a/doc.md"),
            &RevSpec::Head,
            &RevSpec::Index,
            false,
            DEFAULT_CONTEXT_LINES,
        )
        .rows;

        let DiffRow::Changed {
            merged_html: Some(merged),
            ..
        } = &rows[0]
        else {
            panic!("an edited paragraph merges into one copy: {rows:?}");
        };
        assert_eq!(
            merged.matches("<img").count(),
            1,
            "the image moved with its document, so it is not deleted and re-added: {merged}"
        );
    }

    #[test]
    fn an_untouched_image_leaf_survives_a_directory_crossing_rename_untinted() {
        let before = "- alpha\n- ![logo](img/logo.png)\n- gamma\n";
        let after = "- ALPHA\n- ![logo](img/logo.png)\n- gamma\n";

        let rows = diff_markdown_blocks(
            before,
            after,
            "/r",
            "b/doc.md",
            Some("a/doc.md"),
            &RevSpec::Head,
            &RevSpec::Index,
            false,
            DEFAULT_CONTEXT_LINES,
        )
        .rows;

        let DiffRow::Changed {
            before_html,
            after_html,
            ..
        } = &rows[0]
        else {
            panic!("an edited list is a changed row: {rows:?}");
        };
        assert!(
            !before_html.contains("md-removed\"><img"),
            "the untouched image item is not tinted as removed: {before_html}"
        );
        assert!(
            !after_html.contains("md-added\"><img"),
            "the untouched image item is not tinted as added: {after_html}"
        );
    }

    #[test]
    fn diff_cache_key_separates_asset_repos() {
        let commit = |oid: &str| RevSpec::Commit {
            oid: oid.to_string(),
        };
        let keyed = |asset_repo| {
            diff_cache_key(
                "/r",
                asset_repo,
                "d.md",
                None,
                &commit("aaa"),
                &commit("bbb"),
                false,
                3,
            )
        };

        assert_ne!(keyed("/r"), keyed("ssh://delta/r"));
    }

    #[test]
    fn diff_cache_key_separates_old_paths() {
        let commit = |oid: &str| RevSpec::Commit {
            oid: oid.to_string(),
        };
        assert_ne!(
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                Some("a.md"),
                &commit("aaa"),
                &commit("bbb"),
                false,
                3
            ),
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                Some("b.md"),
                &commit("aaa"),
                &commit("bbb"),
                false,
                3
            ),
        );
        assert_ne!(
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                None,
                &commit("aaa"),
                &commit("bbb"),
                false,
                3
            ),
            diff_cache_key(
                "/r",
                "/r",
                "d.md",
                Some("d.md"),
                &commit("aaa"),
                &commit("bbb"),
                false,
                3
            ),
        );
    }

    #[test]
    fn tinted_fragment_strips_sourcepos_and_keeps_only_the_tint_class() {
        // The changed row is a rewrite (over the density fence), so it keeps
        // the whole-leaf tint rather than word marks.
        let before = "| quick brown fox jumps | keep |\n|---|---|\n| 1 | 2 |";
        let after = "| totally different words here | keep |\n|---|---|\n| 1 | 2 |";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { after_html, .. } = &rows[0] else {
            panic!("{rows:?}");
        };
        assert!(
            after_html.contains("md-added"),
            "the rewritten leaf tints added (Source parity), tint survives: {after_html}"
        );
        assert!(
            !after_html.contains("data-sourcepos"),
            "sourcepos is stripped by sanitization: {after_html}"
        );
    }

    #[test]
    fn diff_strips_raw_script_and_does_not_smuggle_a_tint_class_from_text() {
        let before = "clean paragraph";
        let after = "<script>alert(1)</script>\n\ntext md-added here";
        let rows = diff_rows(before, after);
        let dump = rows.iter().fold(String::new(), |mut out, r| {
            let _ = write!(out, "{r:?}");
            out
        });
        assert!(!dump.contains("<script"), "raw <script> stripped: {dump}");
        assert!(
            !dump.contains("class=\"md-added\""),
            "literal 'md-added' text must not become a class attribute: {dump}"
        );
    }

    #[test]
    fn changed_table_word_marks_only_the_changed_cell() {
        let before = "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |";
        let after = "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 99 |";
        let rows = diff_rows(before, after);
        assert_eq!(rows.len(), 1, "the whole table is one row: {rows:?}");
        let DiffRow::Changed {
            before_html,
            after_html,
            merged_html,
            ..
        } = &rows[0]
        else {
            panic!("a one-cell table edit is a Changed row: {rows:?}");
        };
        assert!(
            after_html.contains("<table"),
            "table stays intact: {after_html}"
        );
        assert!(
            after_html.contains(r#"<ins class="md-word-add">99</ins>"#),
            "exactly the changed value is marked added inside its row: {after_html}"
        );
        assert!(
            before_html.contains(r#"<del class="md-word-delete">4</del>"#),
            "the before fragment marks the old value removed: {before_html}"
        );
        assert!(
            !after_html.contains("md-added") && !before_html.contains("md-removed"),
            "a cleanly pairing row carries word marks, not the whole-row wash"
        );
        let merged = merged_html
            .as_deref()
            .expect("a container builds its merged copy from the after skeleton");
        assert!(
            merged.contains(r#"<del class="md-word-delete">4</del>"#)
                && merged.contains(r#"<ins class="md-word-add">99</ins>"#),
            "the single merged copy carries both marks: {merged}"
        );
    }

    #[test]
    fn changed_table_keeps_before_and_after_as_separate_fragments() {
        // A container's Changed carries the before table and the after table
        // as separate fields — the split view pairs them into columns, inline
        // stacks them. Row interleave inside one <table> is merged_html's
        // job, not these two fields'.
        let before = "| a | b |\n|---|---|\n| 1 | 2 |";
        let after = "| a | b |\n|---|---|\n| 9 | 2 |";
        let rows = diff_rows(before, after);
        assert_eq!(
            rows.len(),
            1,
            "the whole table is one Changed row: {rows:?}"
        );
        let DiffRow::Changed {
            before_html,
            after_html,
            merged_html,
            ..
        } = &rows[0]
        else {
            panic!("a one-cell table edit is a Changed row: {rows:?}");
        };
        assert!(
            before_html.contains("md-word-delete") && before_html.contains(">1<"),
            "before fragment: the old value word-marked in place: {before_html}"
        );
        assert!(
            after_html.contains("md-word-add") && after_html.contains(">9<"),
            "after fragment: the new value word-marked in place: {after_html}"
        );
        assert!(
            merged_html.is_some(),
            "the container also builds one merged copy, beside the pair the split view needs"
        );
    }

    #[test]
    fn changed_list_word_marks_only_the_changed_item() {
        let before = "- keep one\n- keep two\n- old third";
        let after = "- keep one\n- keep two\n- new third";
        let rows = diff_rows(before, after);
        assert_eq!(rows.len(), 1, "the whole list is one row: {rows:?}");
        let DiffRow::Changed { after_html, .. } = &rows[0] else {
            panic!("a one-item list edit is a Changed row: {rows:?}");
        };
        assert!(
            after_html.contains(r#"<ins class="md-word-add">new</ins>"#),
            "exactly the changed word is marked inside the item: {after_html}"
        );
        assert!(
            !after_html.contains("md-added"),
            "a cleanly pairing item carries word marks, not the item wash: {after_html}"
        );
    }

    // The merged (suggestion-mode) fragment: one copy of the changed block
    // carrying del and ins marks together, the way docs tools show a
    // suggestion. The single-leaf case is
    // changed_paragraph_word_merges_into_merged_html below.
    #[test]
    fn a_changed_list_carries_a_merged_copy_with_both_marks() {
        let before = "- keep one\n- old third here\n- keep two";
        let after = "- keep one\n- new third here\n- keep two";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { merged_html, .. } = &rows[0] else {
            panic!("a one-word list edit is a Changed row: {rows:?}");
        };

        let merged = merged_html.as_deref().expect("a clean list edit merges");
        assert_eq!(
            merged.matches("<ul").count(),
            1,
            "one copy of the list, not two: {merged}"
        );
        assert!(
            merged.contains(r#"<del class="md-word-delete">old</del>"#)
                && merged.contains(r#"<ins class="md-word-add">new</ins>"#),
            "the changed item carries del and ins together: {merged}"
        );
    }

    #[test]
    fn a_deleted_item_appears_tinted_inside_the_merged_copy() {
        let before = "- keep one\n- doomed item\n- keep two";
        let after = "- keep one\n- keep two";
        let rows = diff_rows(before, after);
        let DiffRow::Changed {
            merged_html,
            before_span,
            ..
        } = &rows[0]
        else {
            panic!("an item deletion is a Changed row: {rows:?}");
        };

        assert_eq!(*before_span, [1, 3]);

        let merged = merged_html.as_deref().expect("an item deletion merges");
        assert!(
            merged.contains("doomed item"),
            "the deleted item is present in the one copy: {merged}"
        );
        assert!(
            merged.contains(r#"class="md-removed""#),
            "the deleted item is tinted removed: {merged}"
        );
        let doomed = merged.find("doomed item").unwrap();
        let keep_two = merged.find("keep two").unwrap();
        assert!(
            doomed < keep_two,
            "the deleted item sits in reading order: {merged}"
        );
    }

    // Editing the last surviving item and deleting the items after it in one
    // change: the deletions anchor on a leaf whose element the splice already
    // replaced, which must not cost the merged copy.
    #[test]
    fn tail_deletions_after_an_edited_last_item_keep_the_merged_copy() {
        let before = "- keep\n- alpha one x\n- beta two y\n- gamma three z";
        let after = "- keep\n- alpha uno x\n- beta dos y";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { merged_html, .. } = &rows[0] else {
            panic!("the list edit is a Changed row: {rows:?}");
        };

        let merged = merged_html
            .as_deref()
            .expect("cleanly merging pairs plus a tail deletion still merge");
        assert!(
            merged.contains("gamma three z") && merged.contains(r#"class="md-removed""#),
            "the deleted tail item is present and tinted: {merged}"
        );
        assert!(
            merged.contains(r#"<ins class="md-word-add">uno</ins>"#),
            "the edited pair keeps its marks: {merged}"
        );
    }

    // Deleting a table's only body row anchors on the header; the red row
    // must land in the table body's position, never inside <thead>.
    #[test]
    fn a_deleted_only_body_row_lands_outside_the_header_section() {
        let before = "| h1 | h2 |\n|---|---|\n| a | b |";
        let after = "| h1 | h2 |\n|---|---|";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { merged_html, .. } = &rows[0] else {
            panic!("the row deletion is a Changed row: {rows:?}");
        };

        let merged = merged_html.as_deref().expect("a row deletion merges");
        let thead_close = merged.find("</thead>").expect("a header section");
        let removed = merged
            .find(r#"class="md-removed""#)
            .expect("the deleted row is tinted");
        assert!(
            removed > thead_close,
            "the removed row sits after the header section: {merged}"
        );
    }

    #[test]
    fn a_dense_rewrite_has_no_merged_copy() {
        let before = "the quick brown fox jumps over the lazy dog";
        let after = "metrics are flushed every thirty seconds regardless";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { merged_html, .. } = &rows[0] else {
            panic!("a rewrite is a Changed row: {rows:?}");
        };

        assert!(
            merged_html.is_none(),
            "a rewrite falls back to the before/after pair: {merged_html:?}"
        );
    }

    // The dotfiles baccec9 repro, rendered view: one clause removed from the
    // first bullet washed the whole item red/green. A cleanly pairing leaf
    // now carries word marks inside the item instead.
    #[test]
    fn changed_list_item_word_marks_exactly_the_removed_clause() {
        let before = "- On conflict, the more specific rule governs. The repo's own file wins over this skill. A language file wins over this core file.\n- Resolve conflicts out loud.\n- Apply these patterns in proportion.";
        let after = "- On conflict, the more specific rule governs. A language file wins over this core file.\n- Resolve conflicts out loud.\n- Apply these patterns in proportion.";
        let rows = diff_rows(before, after);
        assert_eq!(rows.len(), 1, "the whole list is one row: {rows:?}");
        let DiffRow::Changed {
            before_html,
            after_html,
            ..
        } = &rows[0]
        else {
            panic!("a one-clause list edit is a Changed row: {rows:?}");
        };

        assert!(
            before_html.contains("md-word-delete"),
            "the removed clause carries a word mark in the before copy: {before_html}"
        );
        assert!(
            !before_html.contains("md-removed"),
            "no whole-item wash when the leaf word-merges: {before_html}"
        );
        let marked = before_html
            .split("md-word-delete")
            .nth(1)
            .expect("a marked clause");
        assert!(
            marked.contains("repo's own file wins over this skill"),
            "the mark covers the removed clause: {before_html}"
        );
        assert!(
            !after_html.contains("md-word-add") && !after_html.contains("md-added"),
            "a pure deletion leaves the after copy clean: {after_html}"
        );
    }

    // The reflowed real repro moves line breaks around; the resulting
    // whitespace-only del/ins slivers must not survive to the screen.
    #[test]
    fn whitespace_only_slivers_never_reach_a_word_mark() {
        let before = "- On conflict, the more specific rule governs. The repo's own AGENTS.md or CLAUDE.md\n  wins over this skill. A language file wins over this core file. The doctrine holds\n  the reasons at principle level and wins where this skill seems to differ from it.\n- Resolve conflicts out loud.";
        let after = "- On conflict, the more specific rule governs. A language file wins over this core\n  file. The doctrine holds the reasons at principle level and wins where this skill\n  seems to differ from it.\n- Resolve conflicts out loud.";
        let rows = diff_rows(before, after);
        let DiffRow::Changed {
            before_html,
            after_html,
            ..
        } = &rows[0]
        else {
            panic!("the edited list is a Changed row: {rows:?}");
        };

        for html in [before_html, after_html] {
            for text in regex_lite_marks(html) {
                assert!(
                    !text.trim().is_empty(),
                    "whitespace-only mark {text:?} must not survive: {html}"
                );
            }
        }
    }

    /// The text inside every del/ins word mark of a fragment.
    fn regex_lite_marks(html: &str) -> Vec<String> {
        let mut out = Vec::new();
        for open in [
            "<del class=\"md-word-delete\">",
            "<ins class=\"md-word-add\">",
        ] {
            let close = if open.starts_with("<del") {
                "</del>"
            } else {
                "</ins>"
            };
            let mut rest = html;
            while let Some(i) = rest.find(open) {
                rest = &rest[i + open.len()..];
                let Some(j) = rest.find(close) else { break };
                out.push(rest[..j].to_string());
                rest = &rest[j..];
            }
        }
        out
    }

    // A markup-only edit (an HTML comment, raw inline HTML) renders
    // identically on both sides, so a word merge has nothing to mark; the
    // pair keeps the wash so the change stays visible at all.
    #[test]
    fn a_markup_only_leaf_change_keeps_the_wash() {
        let before = "- alpha <!-- old --> beta gamma delta\n- keep";
        let after = "- alpha <!-- new --> beta gamma delta\n- keep";
        let rows = diff_rows(before, after);
        let DiffRow::Changed {
            before_html,
            after_html,
            ..
        } = &rows[0]
        else {
            panic!("a markup-only edit is a Changed row: {rows:?}");
        };

        assert!(
            before_html.contains("md-removed") && after_html.contains("md-added"),
            "an invisible edit keeps the leaf wash: {before_html} / {after_html}"
        );
        assert!(
            !before_html.contains("md-word-delete"),
            "nothing to word-mark on identical renders: {before_html}"
        );
    }

    // A table row's standalone render carries its section tag (<thead>, an
    // unclosed <tbody> on the first body row); the splice must strip it so
    // the marked row sits in the container's own section, never a nested or
    // duplicate one.
    #[test]
    fn a_header_row_edit_word_marks_inside_a_single_thead() {
        let before = "| old head | b |\n|---|---|\n| 1 | 2 |";
        let after = "| new head | b |\n|---|---|\n| 1 | 2 |";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { after_html, .. } = &rows[0] else {
            panic!("a header edit is a Changed row: {rows:?}");
        };

        assert_eq!(
            after_html.matches("<thead").count(),
            1,
            "one header section, never a nested or duplicate one: {after_html}"
        );
        assert!(
            after_html.contains(r#"<ins class="md-word-add">new</ins>"#),
            "the changed header word is marked in place: {after_html}"
        );
    }

    // A leaf rewritten past the density fence keeps the whole-item wash: no
    // emphasis is better than wrong emphasis.
    #[test]
    fn a_rewritten_leaf_keeps_the_whole_item_wash() {
        let before = "- keep one\n- the quick brown fox jumps over the lazy dog";
        let after = "- keep one\n- metrics are flushed every thirty seconds regardless";
        let rows = diff_rows(before, after);
        let DiffRow::Changed {
            before_html,
            after_html,
            ..
        } = &rows[0]
        else {
            panic!("a rewritten item is a Changed row: {rows:?}");
        };

        assert!(
            before_html.contains("md-removed") && after_html.contains("md-added"),
            "a rewrite keeps the leaf wash: {before_html} / {after_html}"
        );
        assert!(
            !before_html.contains("md-word-delete") && !after_html.contains("md-word-add"),
            "no word marks on a rewrite: {before_html} / {after_html}"
        );
    }

    // AC2: whole items inserted or deleted keep the per-item tint.
    #[test]
    fn an_inserted_item_keeps_the_per_item_tint() {
        let before = "- keep one\n- keep two";
        let after = "- keep one\n- brand new item\n- keep two";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { after_html, .. } = &rows[0] else {
            panic!("an inserted item is a Changed row: {rows:?}");
        };

        assert_eq!(
            after_html.matches("md-added").count(),
            1,
            "exactly the inserted item tints added: {after_html}"
        );
        assert!(
            !after_html.contains("md-word-add"),
            "an inserted item is a tint, not word marks: {after_html}"
        );
    }

    #[test]
    fn changed_paragraph_word_merges_into_merged_html() {
        let before = "the quick brown fox";
        let after = "the slow brown fox";
        let rows = diff_rows(before, after);
        assert_eq!(rows.len(), 1, "a same-kind edit is one row: {rows:?}");
        let DiffRow::Changed { merged_html, .. } = &rows[0] else {
            panic!("a small word edit is a Changed row: {rows:?}");
        };
        let merged_html = merged_html
            .as_deref()
            .expect("a single-leaf paragraph edit produces an inline merged copy");
        assert!(
            merged_html.contains(r#"<del class="md-word-delete">quick</del>"#),
            "the removed word is wrapped in md-word-delete and survives sanitize: {merged_html}"
        );
        assert!(
            merged_html.contains(r#"<ins class="md-word-add">slow</ins>"#),
            "the added word is wrapped in md-word-add and survives sanitize: {merged_html}"
        );
    }

    #[test]
    fn changed_paragraph_word_marks_each_split_column() {
        // The split columns of a single-leaf block used to ship the two plain
        // renders, leaving the frontend nothing to point at but the whole-block
        // wash: the reader compared two full paragraphs to find the edit and read
        // the prose through a red or green field. Each column now marks its own
        // side of the change, the way a container leaf has since TRUNK-71.
        let before = "the quick brown fox";
        let after = "the slow brown fox";
        let rows = diff_rows(before, after);
        let DiffRow::Changed {
            before_html,
            after_html,
            has_tints,
            ..
        } = &rows[0]
        else {
            panic!("a small word edit is a Changed row: {rows:?}");
        };

        assert!(
            before_html.contains(r#"<del class="md-word-delete">quick</del>"#),
            "the before column marks the word that left: {before_html}"
        );
        assert!(
            !visible(before_html).iter().any(|w| w == "slow"),
            "and never shows the word that arrived: {before_html}"
        );
        assert!(
            after_html.contains(r#"<ins class="md-word-add">slow</ins>"#),
            "the after column marks the word that arrived: {after_html}"
        );
        assert!(
            !visible(after_html).iter().any(|w| w == "quick"),
            "and never shows the word that left: {after_html}"
        );
        assert!(
            has_tints,
            "the marks carry the highlight, so the wash comes off: {rows:?}"
        );
    }

    #[test]
    fn a_mark_the_reader_cannot_see_sends_the_columns_back_to_the_wash() {
        // Three shapes where a mark reaches the fragment and shows nothing. A
        // heading whose level changed pairs its `<h2>` tags as a changed run, so
        // the strike covers every word and no unmarked text is left to read it
        // against. A raw HTML placeholder the sanitizer removes leaves an empty
        // mark that paints nothing. An image-only paragraph has no text to mark
        // at all, and its plain renders are the source lines, where the edit
        // shows. Each one dropped the wash while pointing at nothing.
        for (before, after) in [
            ("## a title", "### a title"),
            ("line one<br>line two", "line one line two"),
            ("![one](a.png)", "![two](a.png)"),
        ] {
            let rows = diff_rows(before, after);
            let DiffRow::Changed {
                before_html,
                after_html,
                has_tints,
                ..
            } = &rows[0]
            else {
                panic!("{before:?} -> {after:?} is a Changed row: {rows:?}");
            };

            assert!(
                !before_html.contains("md-word") && !after_html.contains("md-word"),
                "{before:?} -> {after:?} ships the plain renders: {before_html:?} / {after_html:?}"
            );
            assert!(
                !has_tints,
                "{before:?} -> {after:?} keeps the wash: {rows:?}"
            );
        }
    }

    #[test]
    fn a_quote_that_swaps_its_only_leaf_for_an_image_keeps_both_columns() {
        // `raw_html` is empty for a leaf-bearing side, and one row's two sides
        // can disagree about being leaf-bearing. Where the other side carries no
        // word either, the density fence has nothing to weigh and lets the merge
        // through, and merging an empty fragment emits an empty column: the
        // whole old side, or the whole new one, missing from the split view.
        for (before, after) in [
            ("> - one\n> - two", "> ![alt](img.png)"),
            ("> ![alt](img.png)", "> - one\n> - two"),
            ("> - one\n> - two", "> <!-- c -->"),
        ] {
            let rows = diff_rows(before, after);
            let DiffRow::Changed {
                before_html,
                after_html,
                ..
            } = &rows[0]
            else {
                panic!("{before:?} -> {after:?} is a Changed row: {rows:?}");
            };

            assert!(
                !before_html.trim().is_empty() && !after_html.trim().is_empty(),
                "{before:?} -> {after:?} keeps both columns: {before_html:?} / {after_html:?}"
            );
            assert!(
                illegible_rows(&rows).is_empty(),
                "{before:?} -> {after:?}: {:?}",
                illegible_rows(&rows)
            );
            assert!(
                !before_html.contains("md-word") && !after_html.contains("md-word"),
                "{before:?} -> {after:?} takes the plain renders and the wash: \
                 {before_html:?} / {after_html:?}"
            );
        }
    }

    #[test]
    fn a_paragraph_the_word_merge_refuses_keeps_the_split_wash() {
        // Every shape the merge declines ships the two plain renders: a
        // rewrite past the density fence, a code fence and a quoted code fence
        // (invariant §4, which kind alone misses inside a quote), and a reflow
        // that changes no rendered word. The wash is then the only thing on screen
        // saying the row changed, so `has_tints` must not claim otherwise.
        for (before, after) in [
            (
                "alpha beta gamma delta epsilon zeta",
                "one two three four five six",
            ),
            ("```rust\nlet x = 1;\n```", "```rust\nlet x = 2;\n```"),
            (
                "> text\n>\n> ```rust\n> let x = 1;\n> ```",
                "> text\n>\n> ```rust\n> let x = 2;\n> ```",
            ),
            (
                "one two three\nfour five six",
                "one two\nthree four five six",
            ),
        ] {
            let rows = diff_rows(before, after);
            let DiffRow::Changed {
                before_html,
                after_html,
                has_tints,
                ..
            } = &rows[0]
            else {
                panic!("{before:?} -> {after:?} is a Changed row: {rows:?}");
            };

            assert!(
                !before_html.contains("md-word-delete") && !after_html.contains("md-word-add"),
                "{before:?} -> {after:?} carries no word mark: {before_html} / {after_html}"
            );
            assert!(
                !has_tints,
                "{before:?} -> {after:?} keeps the wash: {rows:?}"
            );
        }
    }

    #[test]
    fn code_block_change_has_before_after_but_no_merged_copy() {
        // A fenced code block is single-leaf but must never reach the word-token
        // merge (invariant §4): merged_html stays None so highlighted <pre><code>
        // is never htmldiff'd — it renders as before/after (columns or stacked).
        let before = "```rust\nlet x = 1;\n```";
        let after = "```rust\nlet x = 2;\n```";
        let rows = diff_rows(before, after);
        let DiffRow::Changed {
            before_html,
            after_html,
            merged_html,
            ..
        } = &rows[0]
        else {
            panic!("a code fence edit is a Changed row: {rows:?}");
        };
        assert!(
            merged_html.is_none(),
            "a code fence never word-merges: {merged_html:?}"
        );
        assert!(
            before_html.contains("<pre>") && after_html.contains("<pre>"),
            "before/after carry the highlighted code fragments: {before_html} / {after_html}"
        );
    }

    #[test]
    fn dense_rewrite_has_no_merged_copy() {
        // A paragraph rewritten to disjoint words trips the density guard, so
        // merged_html is None (no confetti) — it renders as before/after instead.
        let before = "alpha beta gamma delta epsilon zeta";
        let after = "one two three four five six";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { merged_html, .. } = &rows[0] else {
            panic!("a same-kind rewrite is still a Changed row: {rows:?}");
        };
        assert!(
            merged_html.is_none(),
            "a dense rewrite must not emit a confetti word diff: {merged_html:?}"
        );
    }

    #[test]
    fn identical_docs_with_local_images_stay_unchanged_across_revs() {
        // The image rewrite embeds each side's REV in the URL (rev=head vs
        // rev=working-tree), so rendered html differs between sides even for
        // identical markdown. Anchor matching must compare rev-independent
        // identity, or every image-bearing block shows as a spurious change.
        let md = "# Title\n\n![logo](./img/logo.png) same caption\n\ntail para";
        let rows = diff_rows(md, md);
        assert!(
            rows.iter().all(|r| matches!(r, DiffRow::Unchanged { .. })),
            "identical docs are all-unchanged regardless of image rev URLs: {rows:?}"
        );
    }

    #[test]
    fn a_markup_only_edit_inside_a_list_marks_the_item_that_changed() {
        // A leaf's signature is its visible text, so unbolding diffs every leaf
        // Equal while the item genuinely changed. The fixture scenario states
        // the wanted behaviour: the item keeps a wash/tint, and no del/ins word
        // marks, since no visible words changed.
        let rows = diff_rows("- **x** item\n- keep", "- x item\n- keep");

        assert!(
            illegible_rows(&rows).is_empty(),
            "the reader can see which item changed: {rows:?}"
        );
        let DiffRow::Changed {
            has_tints,
            after_html,
            merged_html,
            ..
        } = &rows[0]
        else {
            panic!("one changed list: {rows:?}");
        };
        assert!(has_tints, "the changed item carries a tint: {rows:?}");
        assert!(
            after_html.contains("md-added"),
            "the tint lands on the item that changed: {after_html}"
        );
        assert!(
            !after_html.contains("<li class=\"md-added\">keep</li>"),
            "the untouched item is not tinted: {after_html}"
        );
        // The inline view renders the merged copy, so the tint has to land there
        // too: asserting only on after_html passed while the reader still saw a
        // plain list, which is what the app scenario caught.
        let merged = merged_html.as_deref().unwrap_or_default();
        assert!(
            merged.contains("md-added"),
            "the merged copy the inline view renders carries the tint: {merged}"
        );
        assert!(
            !merged.contains("md-word-"),
            "no del/ins marks: no visible words changed: {merged}"
        );
    }

    #[test]
    fn a_reflowed_list_item_is_not_tinted_as_changed() {
        // The leaf's rendered html keeps the source's newlines, but HTML
        // collapses whitespace when it displays them, so a rewrap changes the
        // string without changing one rendered word. Tinting it would put a
        // green item under the view's own "renders identically" note.
        let rows = diff_rows(
            "- alpha beta\n  gamma delta\n- keep",
            "- alpha beta gamma delta\n- keep",
        );
        let DiffRow::Changed {
            has_tints,
            renders_identically,
            after_html,
            ..
        } = &rows[0]
        else {
            panic!("one changed list: {rows:?}");
        };

        assert!(
            renders_identically,
            "a rewrap renders identically: {rows:?}"
        );
        assert!(
            !has_tints,
            "and so carries no tint contradicting that: {after_html}"
        );
    }

    #[test]
    fn a_list_item_holding_an_unchanged_image_is_not_tinted() {
        // The markup-only tint compares rendered leaf html, which carries each
        // side's rev in any image URL. Comparing it raw would tint every item
        // holding an untouched image whenever a sibling changed.
        let rows = diff_rows(
            "- ![logo](a.png) one\n- two",
            "- ![logo](a.png) one\n- three",
        );
        let DiffRow::Changed { after_html, .. } = &rows[0] else {
            panic!("one changed list: {rows:?}");
        };

        assert!(
            !after_html.contains(">![logo]") && !after_html.contains("md-added\">\n<img"),
            "the untouched image item carries no tint: {after_html}"
        );
        let tinted_items = after_html.matches("md-added").count();
        assert_eq!(
            tinted_items, 1,
            "only the item that changed is tinted: {after_html}"
        );
    }

    #[test]
    fn illegible_rows_is_not_fooled_by_a_document_that_names_the_mark_classes() {
        // The oracle used to ask whether the shown copy contained "md-word-".
        // This repository's own rule file contains that string, so a document
        // about the diff view could describe itself as marked and the gate would
        // pass an unmarked row. Detection keys on the emitted opening tag, which
        // sanitization strips from author input and a code span escapes.
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "<p>the md-word-delete class marks removals, see a.png</p>".into(),
            after_html: "<p>the md-word-delete class marks removals, see b.png</p>".into(),
            merged_html: Some("<p>the md-word-delete class marks removals, see b.png</p>".into()),
            hunk_merged_html: None,
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: false,
            renders_identically: false,
            after_start: 1,
            after_end: 1,
        }];

        let found = illegible_rows(&rows);
        assert_eq!(
            found.len(),
            1,
            "prose naming the class is not a mark: {found:?}"
        );
    }

    #[test]
    fn a_merge_that_marks_nothing_falls_back_to_the_visible_pair() {
        // A markup-only edit can diff to all-Equal, and an unmarked merged copy
        // then tells the reader nothing about a row the view calls changed. The
        // container path already refuses such a merge; the single-leaf path must
        // too, or the fallback pair the reader could compare never renders.
        let merged = html_token_merge("<p>same words</p>", "<p>same words</p>");
        assert!(
            merged.is_none(),
            "a merge with no marks is refused so the pair renders: {merged:?}"
        );
    }

    #[test]
    fn marks_an_image_sees_through_a_nested_del() {
        // The helper decides whether the image tests pass, so its own blind
        // spots are theirs. A mark run can wrap the element it is made of.
        assert!(marks_an_image(
            "<del class=\"md-word-delete\"><del>x</del> <img src=\"y\"></del>"
        ));
        assert!(marks_an_image(
            "<ins class=\"md-word-add\"><ins>x</ins><img src=\"y\"></ins>"
        ));
        assert!(marks_an_image(
            "<del class=\"md-word-delete\"><img src=\"x\"></del>"
        ));
        assert!(!marks_an_image(
            "<del class=\"md-word-delete\">word</del><img src=\"x\">"
        ));
        assert!(!marks_an_image("<p><img src=\"x\"> plain</p>"));
        assert!(marks_an_image(
            "<del class=\"md-word-delete\">a</del>b<del class=\"md-word-delete\"><img></del>"
        ));
    }

    #[test]
    fn strip_asset_rev_blanks_only_the_rev_and_leaves_other_text() {
        // The value runs to the next param, quote or tag end — never past it,
        // or the path that follows would be swallowed and two different images
        // would compare equal.
        let img = |rev: &str, path: &str| {
            format!("<img src=\"trunk-asset://asset/?repo=%2Fr&amp;rev={rev}&amp;path={path}\">")
        };

        assert_eq!(
            strip_asset_rev(&img("head", "a.png")),
            strip_asset_rev(&img("working-tree", "a.png")),
            "the same image across two revs shares one key"
        );
        assert_ne!(
            strip_asset_rev(&img("head", "a.png")),
            strip_asset_rev(&img("head", "b.png")),
            "a different path is a different key"
        );
        assert_eq!(
            strip_asset_rev("plain words, no url"),
            "plain words, no url",
            "ordinary text is untouched"
        );
        for prose in ["say rev=head aloud", "the prev=old flag", "`--rev=main`"] {
            assert_eq!(
                strip_asset_rev(prose),
                prose,
                "a rev token outside an asset URL is ordinary prose"
            );
        }
        assert_ne!(
            strip_asset_rev(&format!("{} alt=\"rev=1\"", img("head", "a.png"))),
            strip_asset_rev(&format!("{} alt=\"rev=2\"", img("head", "a.png"))),
            "a rev token in visible alt text is content, not the asset rev"
        );

        let two = |rev: &str| format!("{} and {}", img(rev, "a.png"), img(rev, "b.png"));
        assert_eq!(
            strip_asset_rev(&two("head")),
            strip_asset_rev(&two("working-tree")),
            "every asset URL in the fragment is normalized, not just the first"
        );
        assert!(
            strip_asset_rev(&two("head")).contains("path=a.png")
                && strip_asset_rev(&two("head")).contains("path=b.png"),
            "blanking a rev never swallows the params after it"
        );
    }

    #[test]
    fn a_rev_token_in_prose_is_not_mistaken_for_an_asset_rev() {
        // `rev=` is only meaningful as a query param of a trunk-asset URL. A Git
        // GUI's own docs are full of `--rev=` in prose and code spans; treating
        // those as rev noise makes a real edit compare equal and land on screen
        // with nothing marking it.
        for (before, after) in [
            ("The prev=old flag stays", "The prev=new flag stays"),
            ("Set rev=abc here", "Set rev=def here"),
            ("`--rev=old` matters", "`--rev=new` matters"),
        ] {
            let rows = diff_rows(before, after);
            assert!(
                illegible_rows(&rows).is_empty(),
                "a changed rev token in prose stays legible: {before:?} -> {after:?}: {rows:?}"
            );
            // Legibility alone would also be satisfied by the merge refusing and
            // the pair rendering, so assert the words are marked: the reader sees
            // WHICH word changed, not just two copies to compare.
            let merged = merged_of(&rows);
            assert!(
                merged.contains("md-word-delete") && merged.contains("md-word-add"),
                "the changed word itself is marked: {before:?} -> {after:?}: {merged}"
            );
        }
    }

    #[test]
    fn an_image_whose_alt_text_changed_is_still_marked() {
        // The rev rides in the src attribute. Alt text is visible words, so a
        // change to it is a change the reader must see, even when the alt text
        // happens to contain `rev=`.
        let rows = diff_rows("![rev=1 logo](a.png) tail", "![rev=2 logo](a.png) tail");
        assert!(
            illegible_rows(&rows).is_empty(),
            "a changed caption stays legible: {rows:?}"
        );
    }

    #[test]
    fn unchanged_image_is_not_struck_when_a_neighbouring_word_changes() {
        // The asset URL embeds each side's rev, so one unchanged image renders
        // as two different <img> tags. A word merge that diffs the raw tag marks
        // the image deleted-and-re-added: a README badge, edited anywhere in its
        // paragraph, shows struck through and duplicated beside itself.
        let rows = diff_rows("![logo](a.png) caption old", "![logo](a.png) caption new");
        let merged = merged_of(&rows);

        assert!(
            !marks_an_image(&merged),
            "an unchanged image carries no del/ins marks: {merged}"
        );
        assert!(
            merged.contains("<del class=\"md-word-delete\">old</del>"),
            "the changed word is still struck: {merged}"
        );
        assert!(
            merged.contains("<ins class=\"md-word-add\">new</ins>"),
            "the added word is still marked: {merged}"
        );
    }

    #[test]
    fn a_genuinely_changed_image_is_still_marked() {
        // The rev is noise; the path is the image's identity. Swapping the file
        // must survive the normalization that hides the rev.
        let rows = diff_rows("![logo](a.png) caption", "![logo](b.png) caption");
        let merged = merged_of(&rows);

        assert!(
            marks_an_image(&merged),
            "a different image path still marks as changed: {merged}"
        );
    }

    #[test]
    fn rewrapped_paragraph_reads_as_changed_matching_source() {
        // The pivot's defining semantics: rows derive from the plain-text line
        // diff, so a reflow IS a change — exactly what Source shows. (The old
        // signature model compared whitespace-collapsed text and hid it.)
        let before = "the quick brown fox\njumps over the lazy dog";
        let after = "the quick brown fox jumps over\nthe lazy dog";
        let rows = diff_rows(before, after);
        assert_eq!(rows.len(), 1, "one paragraph: {rows:?}");
        assert!(
            matches!(rows[0], DiffRow::Changed { .. }),
            "a reflow-only edit is a same-kind change, never Unchanged: {rows:?}"
        );
    }

    #[test]
    fn ignore_whitespace_compares_lines_with_all_whitespace_stripped() {
        // git -w semantics: "foo bar" and "foobar" compare EQUAL — not just
        // collapsed runs (-b), ALL whitespace is stripped from the line key.
        let before = "foo bar\n\nother para";
        let after = "foobar\n\nother para";

        let ignored = diff_md_ws(before, after, true);
        assert!(
            ignored
                .rows
                .iter()
                .all(|r| matches!(r, DiffRow::Unchanged { .. })),
            "a whitespace-only line edit is unchanged under the flag: {:?}",
            ignored.rows
        );
        assert!(
            ignored.whitespace_only,
            "the sources differ, so the whitespace note explains the empty diff"
        );

        let shown = diff_md_ws(before, after, false);
        assert!(
            shown
                .rows
                .iter()
                .any(|r| !matches!(r, DiffRow::Unchanged { .. })),
            "without the flag the same edit shows, matching Source: {:?}",
            shown.rows
        );
    }

    #[test]
    fn ignore_whitespace_still_shows_real_edits_with_the_actual_content() {
        // The stripped keys drive CLASSIFICATION only; the original lines still
        // render, so a real edit shows its true after-side content.
        let before = "the quick fox\n\nctx";
        let after = "the  slow fox\n\nctx";
        let diff = diff_md_ws(before, after, true);
        let changed = diff
            .rows
            .iter()
            .find_map(|r| match r {
                DiffRow::Changed { after_html, .. } => Some(after_html),
                _ => None,
            })
            .expect("a real word edit stays visible under the flag");
        assert!(
            changed.contains("  slow"),
            "rendered content is the original line, not the stripped key: {changed}"
        );
        assert_eq!(
            visible(changed).join(" "),
            "the slow fox",
            "and the whole line reaches the screen: {changed}"
        );
        assert!(!diff.whitespace_only);
    }

    #[test]
    fn blank_line_only_insert_yields_no_tinted_rows_and_flags_whitespace_only() {
        // Rendered output cannot represent a blank line between blocks; the
        // orphan is ignored, but the flag tells the frontend to explain that
        // instead of claiming "No changes".
        let before = "first para\n\nsecond para";
        let after = "first para\n\n\nsecond para";
        let diff = diff_md(before, after);
        assert!(
            diff.rows
                .iter()
                .all(|r| matches!(r, DiffRow::Unchanged { .. })),
            "a blank-line-only edit tints nothing: {:?}",
            diff.rows
        );
        assert!(
            diff.whitespace_only,
            "the invisible change is flagged so the frontend can say so"
        );
    }

    /// A rewrap changes the source lines but not one rendered word, so the row
    /// is `Changed` with nothing to tint and renders as an untinted paragraph
    /// the reader cannot tell from an unchanged one. The row says so instead.
    #[test]
    fn a_rewrapped_paragraph_reports_that_it_renders_identically() {
        let before = "State a finding as fact. No headline in front of it,\nand no account of how or when you found it.";
        let after = "State a finding as fact. No headline in\nfront of it, and no account of how or when\nyou found it.";
        let rows = diff_rows(before, after);
        let DiffRow::Changed {
            renders_identically,
            has_tints,
            ..
        } = &rows[0]
        else {
            panic!("a reflow stays a Changed row: {rows:?}");
        };
        assert!(!has_tints, "nothing to tint: {rows:?}");
        assert!(
            *renders_identically,
            "the row must say the two sides render the same: {rows:?}"
        );
    }

    /// The flag is about the RENDERED text, not the source: a real word edit
    /// renders differently and must never claim otherwise, or the note would
    /// tell the reader to ignore a change that matters.
    #[test]
    fn a_real_word_edit_never_reports_rendering_identically() {
        let rows = diff_rows("the quick fox", "the slow fox");
        let DiffRow::Changed {
            renders_identically,
            ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        assert!(!*renders_identically, "{rows:?}");
    }

    /// A markup-only edit DOES render differently — the bold is gone — so it
    /// keeps its wash and must not be called identical.
    #[test]
    fn a_markup_only_edit_never_reports_rendering_identically() {
        let rows = diff_rows(
            "compare **the baseline** first",
            "compare the baseline first",
        );
        let DiffRow::Changed {
            renders_identically,
            ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        assert!(!*renders_identically, "{rows:?}");
    }

    /// A raw-HTML block is stripped to nothing by the sanitizer, so a changed
    /// one used to reach the reader as two empty tinted blocks under the note
    /// "Reflowed — renders identically" — the opposite of the truth, since its
    /// content is exactly what changed (TRUNK-132). The rendered view falls
    /// back to the block's raw source so the change is on screen.
    #[test]
    fn a_changed_html_block_shows_its_source_instead_of_rendering_empty() {
        let rows = diff_rows("<examples>\n<foo>\n", "<examples>\n<bar>\n");
        let DiffRow::Changed {
            before_html,
            after_html,
            renders_identically,
            ..
        } = &rows[0]
        else {
            panic!("expected Changed: {rows:?}");
        };
        assert!(
            visible(before_html).iter().any(|w| w.contains("foo")),
            "the before source reaches the reader: {rows:?}"
        );
        assert!(
            visible(after_html).iter().any(|w| w.contains("bar")),
            "the after source reaches the reader: {rows:?}"
        );
        assert!(
            !*renders_identically,
            "the two sides do NOT render the same text, so the reflow note must not fire: {rows:?}"
        );
    }

    /// The oracle trusted a `renders_identically` claim on its own. A row with
    /// no visible text on either side satisfied it while showing the reader
    /// nothing, which is how TRUNK-132 shipped past the TRUNK-104 gate.
    #[test]
    fn illegible_rows_rejects_an_identical_render_claim_with_no_visible_text() {
        let rows = vec![DiffRow::Changed {
            before_span: [1, 1],
            before_html: "\n".to_string(),
            after_html: "\n".to_string(),
            merged_html: None,
            hunk_merged_html: None,
            hunk_before_html: None,
            hunk_after_html: None,
            has_tints: false,
            renders_identically: true,
            after_start: 1,
            after_end: 2,
        }];
        assert!(
            !illegible_rows(&rows).is_empty(),
            "both sides blank: the identical-render claim is vacuous and the row is illegible"
        );
    }

    /// An image carries its content in an attribute, not in text, so the
    /// emptiness test read an image-only block as blank and the split columns
    /// showed the reader `![alt](file.svg)` in a code box while the inline copy
    /// rendered the picture. Both views must show the image.
    #[test]
    fn a_changed_image_block_renders_the_image_in_both_views() {
        let rows = diff_rows("# T\n\n![old](one.svg)\n", "# T\n\n![new](two.svg)\n");
        let DiffRow::Changed {
            before_html,
            after_html,
            merged_html,
            ..
        } = &rows[1]
        else {
            panic!("expected the image block changed: {rows:?}");
        };

        assert!(
            before_html.contains("<img") && after_html.contains("<img"),
            "the split columns render the image rather than its source: {rows:?}"
        );
        assert!(
            merged_html.as_deref().is_some_and(|m| m.contains("<img")),
            "the inline copy keeps rendering the image: {rows:?}"
        );
    }

    /// The same blindness on a one-sided row: an added image is content, and a
    /// source-fallback code box in its place is the defect.
    #[test]
    fn an_added_image_block_renders_the_image() {
        let rows = diff_rows("intro\n", "intro\n\n![a diagram](pieces.svg)\n");
        let added: Vec<&DiffRow> = rows
            .iter()
            .filter(|r| matches!(r, DiffRow::Added { .. }))
            .collect();
        let DiffRow::Added { html, .. } = added
            .first()
            .unwrap_or_else(|| panic!("an added block: {rows:?}"))
        else {
            unreachable!()
        };

        assert!(
            html.contains("<img"),
            "the added image renders rather than showing its markdown: {rows:?}"
        );
    }

    /// An added or removed raw-HTML block has the same invisibility on its one
    /// side: the reader gets a tinted block with nothing in it.
    #[test]
    fn an_added_html_block_shows_its_source() {
        let rows = diff_rows("intro\n", "intro\n\n<details>\n<summary>hi</summary>\n");
        let added: Vec<&DiffRow> = rows
            .iter()
            .filter(|r| matches!(r, DiffRow::Added { .. }))
            .collect();
        assert!(!added.is_empty(), "an added block: {rows:?}");
        let DiffRow::Added { html, .. } = added[0] else {
            unreachable!()
        };
        assert!(
            !shows_nothing(html),
            "the added HTML block is not a blank green box: {rows:?}"
        );
    }

    /// Unchanged context around an edited HTML block must be readable too,
    /// or the reader sees tinted source floating between blank boxes.
    #[test]
    fn an_unchanged_html_block_shows_its_source() {
        let md = "<keep>\n\npara\n";
        let rows = diff_rows(md, "<keep>\n\npara edited\n");
        let DiffRow::Unchanged { html, .. } = &rows[0] else {
            panic!("expected the html block unchanged first: {rows:?}");
        };
        assert!(
            !shows_nothing(html),
            "the unchanged HTML block is not blank: {rows:?}"
        );
    }

    #[test]
    fn identical_documents_are_not_flagged_whitespace_only() {
        let md = "# Title\n\npara";
        let diff = diff_md(md, md);
        assert!(
            !diff.whitespace_only,
            "no line changes at all → the plain No-changes state"
        );
    }

    #[test]
    fn orphan_link_reference_edit_marks_the_following_block_dirty() {
        // A link-reference definition produces no block of its own; editing its
        // URL dirties a line outside every block span. The non-whitespace orphan
        // must surface on the nearest following block instead of vanishing.
        let before = "[r]: http://old.example\n\nsee [the link][r] here";
        let after = "[r]: http://new.example\n\nsee [the link][r] here";
        let rows = diff_rows(before, after);
        assert!(
            rows.iter().any(|r| !matches!(r, DiffRow::Unchanged { .. })),
            "the orphan edit is visible on a block, not silently dropped: {rows:?}"
        );
    }

    #[test]
    fn zero_block_doc_with_a_real_edit_is_not_whitespace_only() {
        // A doc that is ONLY link-reference definitions produces no blocks at
        // all, so a URL edit has no block to land on. Dropping it is acceptable
        // (rendered output has nothing to show); labeling the diff
        // whitespace-only is a lie about a real edit.
        let before = "[ref]: https://old.example.com\n";
        let after = "[ref]: https://new.example.com\n";
        let diff = diff_md(before, after);
        assert!(
            !diff.whitespace_only,
            "a dropped non-whitespace edit must not report whitespace-only: {:?}",
            diff.rows
        );
    }

    #[test]
    fn zero_block_doc_with_a_whitespace_edit_stays_whitespace_only() {
        let before = "[ref]: https://example.com\n";
        let after = "[ref]: https://example.com\n\n";
        let diff = diff_md(before, after);
        assert!(diff.whitespace_only, "{:?}", diff.rows);
    }

    #[test]
    fn similar_edit_is_changed_type_change_is_remove_plus_add() {
        let edit = diff_rows(
            "kept intro\n\nold body text here",
            "kept intro\n\nold body text there",
        );
        assert!(
            edit.iter().any(|r| matches!(r, DiffRow::Changed { .. })),
            "a same-kind similar edit is one Changed row: {edit:?}"
        );
        assert!(
            !edit
                .iter()
                .any(|r| matches!(r, DiffRow::Added { .. } | DiffRow::Removed { .. })),
            "a similar edit is not split into add/remove: {edit:?}"
        );

        let type_change = diff_rows("hello world", "# hello world");
        assert!(
            !type_change
                .iter()
                .any(|r| matches!(r, DiffRow::Changed { .. })),
            "paragraph → heading must not be a Changed row: {type_change:?}"
        );
        assert!(
            type_change
                .iter()
                .any(|r| matches!(r, DiffRow::Removed { .. }))
                && type_change
                    .iter()
                    .any(|r| matches!(r, DiffRow::Added { .. })),
            "type change is remove + add: {type_change:?}"
        );
    }

    #[test]
    fn trailing_block_added_on_one_side_removed_on_the_other() {
        let before = "# Title\n\nkept para";
        let after = "# Title\n\nkept para\n\nnew para";

        let added = diff_rows(before, after);
        assert_eq!(added.len(), 3, "{added:?}");
        match &added[2] {
            DiffRow::Added { html, .. } => assert!(html.contains("new para"), "{html}"),
            other => panic!("expected Added carrying the after html, got {other:?}"),
        }

        let removed = diff_rows(after, before);
        assert_eq!(removed.len(), 3, "{removed:?}");
        match &removed[2] {
            DiffRow::Removed { html, .. } => assert!(html.contains("new para"), "{html}"),
            other => panic!("expected Removed carrying the before html, got {other:?}"),
        }
    }

    #[test]
    fn formats_a_single_block_node_not_the_whole_document() {
        let arena = comrak::Arena::new();
        let options = build_options();
        let root = comrak::parse_document(&arena, "# Title\n\nbody paragraph", &options);
        let heading = root.children().next().unwrap();
        let html = format_node(heading, &options);
        assert!(
            html.contains("<h1>Title</h1>"),
            "formats the heading block: {html}"
        );
        assert!(
            !html.contains("body paragraph"),
            "must format ONLY the first block, not the whole doc: {html}"
        );
    }

    #[test]
    fn renders_headings_and_emphasis() {
        let html = render_markdown_html("# Title\n\nsome **bold** text", &no_rewrite);
        assert!(html.contains("<h1>"), "heading should render: {html}");
        assert!(html.contains("<strong>bold</strong>"), "bold: {html}");
    }

    #[test]
    fn unchanged_block_reports_its_source_line_span() {
        // The frontend budgets hunk context by source-line distance, so spans are
        // 1-based inclusive and account for the blank-line gaps between blocks: a
        // hard-wrapped paragraph after "# Title\n\n" spans [3,5], not [1,3].
        let md = "# Title\n\nline one\nline two\nline three";
        let rows = diff_rows(md, md);
        let DiffRow::Unchanged {
            after_start,
            after_end,
            ..
        } = &rows[0]
        else {
            panic!("{rows:?}");
        };
        assert_eq!(
            (*after_start, *after_end),
            (1, 1),
            "the heading is source line 1: {rows:?}"
        );
        let DiffRow::Unchanged {
            after_start,
            after_end,
            ..
        } = &rows[1]
        else {
            panic!("{rows:?}");
        };
        assert_eq!(
            (*after_start, *after_end),
            (3, 5),
            "the wrapped paragraph spans lines 3-5 inclusive: {rows:?}"
        );
    }

    #[test]
    fn an_unchanged_heading_row_reports_kind_heading() {
        let md = "# Title\n\nbody";
        let rows = diff_rows(md, md);
        let DiffRow::Unchanged { block_kind, .. } = &rows[0] else {
            panic!("{rows:?}");
        };
        assert_eq!(
            block_kind, "heading",
            "the first block is a heading: {rows:?}"
        );
    }

    #[test]
    fn the_diff_carries_the_after_axis_changed_lines() {
        // before: "# Title\n\nold body\n\nkept para"; after edits line 3 only.
        let before = "# Title\n\nold body\n\nkept para";
        let after = "# Title\n\nnew body\n\nkept para";
        let diff = diff_md(before, after);
        assert_eq!(
            diff.changed_lines,
            vec![3],
            "only line 3 changed on the after axis: {diff:?}"
        );
    }

    #[test]
    fn every_row_kind_carries_its_after_axis_span() {
        // before:  1 "# Title" · 3 "old body" · 5 "kept para" · 7 "- old item"
        // after:   1 "# Title" · 3 "new body" · 5 "kept para" · 7 "tail para"
        // line 3 edits in place (Changed); line 7 changes kind (Removed+Added).
        let before = "# Title\n\nold body\n\nkept para\n\n- old item";
        let after = "# Title\n\nnew body\n\nkept para\n\ntail para";
        let rows = diff_rows(before, after);

        let DiffRow::Unchanged {
            after_start,
            after_end,
            ..
        } = &rows[0]
        else {
            panic!("{rows:?}");
        };
        assert_eq!((*after_start, *after_end), (1, 1), "{rows:?}");

        let DiffRow::Changed {
            after_start,
            after_end,
            ..
        } = &rows[1]
        else {
            panic!("{rows:?}");
        };
        assert_eq!(
            (*after_start, *after_end),
            (3, 3),
            "the in-place edit carries the after block's span: {rows:?}"
        );

        let DiffRow::Removed {
            before_start,
            before_end,
            after_anchor,
            ..
        } = &rows[3]
        else {
            panic!("{rows:?}");
        };
        assert_eq!(
            (*before_start, *before_end),
            (7, 7),
            "the removed list keeps its before span: {rows:?}"
        );
        assert_eq!(
            *after_anchor, 7,
            "the deletion sits where its paired addition landed: {rows:?}"
        );

        let DiffRow::Added {
            after_start,
            after_end,
            ..
        } = &rows[4]
        else {
            panic!("{rows:?}");
        };
        assert_eq!((*after_start, *after_end), (7, 7), "{rows:?}");
    }

    #[test]
    fn unpaired_deletion_anchors_at_the_after_line_it_sits_at() {
        // "GONE" (before line 3) has no after-side partner: it sits at the diff
        // op's new-index — where the next anchor ("b") begins, line 3.
        let rows = diff_rows("a\n\nGONE\n\nb", "a\n\nb");
        let DiffRow::Removed { after_anchor, .. } = &rows[1] else {
            panic!("{rows:?}");
        };
        assert_eq!(*after_anchor, 3, "{rows:?}");
    }

    #[test]
    fn unpaired_deletion_at_eof_anchors_one_past_the_last_after_line() {
        // Trailing newlines on both docs keep "a" an equal line (from_lines
        // includes the newline in the line), so only GONE is dirty.
        let rows = diff_rows("a\n\nGONE\n", "a\n");
        let DiffRow::Removed { after_anchor, .. } = &rows[1] else {
            panic!("{rows:?}");
        };
        assert_eq!(*after_anchor, 2, "{rows:?}");
    }

    #[test]
    fn boundary_shift_merge_demotes_the_leftover_clean_block_to_removed() {
        // Deleting the blank line makes the after side parse ONE paragraph where
        // the before side has two. The only dirty line is a whitespace orphan, so
        // every block is clean — but the leftover before-block "para2" must join
        // the dirty run, never surface as `Unchanged` (that duplicated its content
        // and published before-axis lines in the after-axis span fields).
        let rows = diff_rows("para1\n\npara2", "para1\npara2");

        assert_eq!(rows.len(), 2, "{rows:?}");
        let DiffRow::Changed {
            after_start,
            after_end,
            ..
        } = &rows[0]
        else {
            panic!("{rows:?}");
        };
        assert_eq!((*after_start, *after_end), (1, 2), "{rows:?}");
        let DiffRow::Removed {
            before_start,
            before_end,
            after_anchor,
            ..
        } = &rows[1]
        else {
            panic!("{rows:?}");
        };
        assert_eq!((*before_start, *before_end), (3, 3), "{rows:?}");
        assert_eq!(*after_anchor, 2, "{rows:?}");
    }

    #[test]
    fn boundary_shift_split_demotes_the_leftover_clean_block_to_added() {
        let rows = diff_rows("para1\npara2", "para1\n\npara2");

        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(matches!(&rows[0], DiffRow::Changed { .. }), "{rows:?}");
        let DiffRow::Added {
            after_start,
            after_end,
            ..
        } = &rows[1]
        else {
            panic!("{rows:?}");
        };
        assert_eq!((*after_start, *after_end), (3, 3), "{rows:?}");
    }

    #[test]
    fn a_block_edited_on_one_side_only_is_still_its_counterpart_on_the_other() {
        // The insert lands inside the list, so the before side has no dirty line
        // at all and only the equal lines can say the two lists are the same
        // block. Every block pairs with its opposite number, edited one included.
        let before = "# Title\n\npara\n\n- one\n- two\n\ntail";
        let after = "# Title\n\npara\n\n- one\n- inserted\n- two\n\ntail";

        let pairs = counterpart_pairs(
            &line_diff_ops(before, after),
            &blocks_of(before),
            &blocks_of(after),
        );

        assert_eq!(pairs, vec![(0, 0), (1, 1), (2, 2), (3, 3)], "{pairs:?}");
    }

    #[test]
    fn a_wholly_new_block_has_no_counterpart() {
        // C4: the one-sided advance in emit_rows exists for this shape, so the
        // new block must stay unpaired or propagation would dirty a clean before
        // block and re-break the walk.
        let before = "# Title\n\npara\n\ntail";
        let after = "# Title\n\npara\n\nnew para\n\ntail";

        let pairs = counterpart_pairs(
            &line_diff_ops(before, after),
            &blocks_of(before),
            &blocks_of(after),
        );

        assert_eq!(pairs, vec![(0, 0), (1, 1), (2, 3)], "{pairs:?}");
    }

    // A one-sided intra-block edit — every changed line on one side, none on the
    // other — is the shape that desynced the walk. Six cases: insert and delete,
    // each at the head, middle and end of a container. The end position is the
    // one that refuted marking the before block from the insertion point's
    // position: appending a bullet lands between the list and the following
    // blank line, strictly inside no block at all.
    const LIST_DOC: &str = "# Title\n\npara\n\n- one\n- two\n\ntail";

    #[test]
    fn an_insert_at_the_head_of_a_container_leaves_the_following_block_unchanged() {
        let after = "# Title\n\npara\n\n- prepended\n- one\n- two\n\ntail";

        assert_eq!(row_kinds(LIST_DOC, after), "UUCU");
    }

    #[test]
    fn an_insert_in_the_middle_of_a_container_leaves_the_following_block_unchanged() {
        let after = "# Title\n\npara\n\n- one\n- inserted\n- two\n\ntail";

        assert_eq!(row_kinds(LIST_DOC, after), "UUCU");
    }

    #[test]
    fn an_insert_at_the_end_of_a_container_leaves_the_following_block_unchanged() {
        let after = "# Title\n\npara\n\n- one\n- two\n- appended\n\ntail";

        assert_eq!(row_kinds(LIST_DOC, after), "UUCU");
    }

    #[test]
    fn a_delete_at_the_head_of_a_container_leaves_the_following_block_unchanged() {
        let before = "# Title\n\npara\n\n- doomed\n- one\n- two\n\ntail";

        assert_eq!(row_kinds(before, LIST_DOC), "UUCU");
    }

    #[test]
    fn a_delete_in_the_middle_of_a_container_leaves_the_following_block_unchanged() {
        let before = "# Title\n\npara\n\n- one\n- doomed\n- two\n\ntail";

        assert_eq!(row_kinds(before, LIST_DOC), "UUCU");
    }

    #[test]
    fn a_delete_at_the_end_of_a_container_leaves_the_following_block_unchanged() {
        let before = "# Title\n\npara\n\n- one\n- two\n- doomed\n\ntail";

        assert_eq!(row_kinds(before, LIST_DOC), "UUCU");
    }

    #[test]
    fn a_wholly_new_block_still_yields_one_added_row_and_the_walk_re_anchors() {
        let before = "# Title\n\npara\n\ntail";
        let after = "# Title\n\npara\n\nnew para\n\ntail";

        assert_eq!(row_kinds(before, after), "UUAU");
    }

    #[test]
    fn a_wholly_deleted_block_still_yields_one_removed_row_and_the_walk_re_anchors() {
        let before = "# Title\n\npara\n\ndoomed para\n\ntail";
        let after = "# Title\n\npara\n\ntail";

        assert_eq!(row_kinds(before, after), "UURU");
    }

    #[test]
    fn a_merge_carrying_a_one_sided_edit_does_not_cascade_past_the_merged_block() {
        // Deleting the blank line merges para1 and para2 into one after-side
        // block AND edits it, so the boundary shift and the propagation act on
        // the same region. The merge keeps its demotion to Changed + Removed;
        // what must not happen is para3 riding along.
        let before = "para1\n\npara2\n\npara3";
        let after = "para1\npara2 edited\n\npara3";

        assert_eq!(row_kinds(before, after), "CRU");
    }

    #[test]
    fn ignore_whitespace_pairs_blocks_by_the_lines_that_same_diff_called_equal() {
        // Under -w the list's only line is equal on both sides, so it is the only
        // thing that can pair the two list blocks — and it is equal ONLY once the
        // whitespace is stripped. Pairing from a second diff of the original text
        // would find no equal line inside the list, leave the before block clean,
        // and the cascade would be back.
        let before = "# Title\n\npara\n\n- one\n\ntail";
        let after = "# Title\n\npara\n\n-   one\n- two\n\ntail";

        let diff = diff_md_ws(before, after, true);

        assert_eq!(kinds(&diff.rows), "UUCU");
    }

    /// `has_tints` off the first `Changed` row — the flag the frontend reads to
    /// decide whether the row already points at what changed.
    fn first_changed_has_tints(before: &str, after: &str) -> bool {
        let rows = diff_rows(before, after);
        rows.iter()
            .find_map(|r| match r {
                DiffRow::Changed { has_tints, .. } => Some(*has_tints),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected a Changed row: {rows:?}"))
    }

    #[test]
    fn a_changed_container_with_a_tinted_leaf_reports_has_tints() {
        assert!(first_changed_has_tints("- one item", "- one ITEM"));
    }

    #[test]
    fn a_markup_only_container_edit_reports_tints() {
        // The leaf signature is the whitespace-normalised TEXT, so dropping the
        // emphasis leaves it Equal. The rendered markup is what says the item
        // changed, and the tint is what points the reader at it (TRUNK-101).
        assert!(first_changed_has_tints("- **bold** item", "- bold item"));
    }

    #[test]
    fn a_changed_code_block_reports_no_tints() {
        assert!(!first_changed_has_tints(
            "```rust\nlet x = 1;\n```",
            "```rust\nlet x = 2;\n```"
        ));
    }

    #[test]
    fn has_tints_reaches_the_wire_only_when_a_tint_landed() {
        let tinted = serde_json::to_string(&diff_rows("- one item", "- one ITEM")).unwrap();
        // A container whose leaves render identically: only the list marker
        // changed, which is source syntax the render does not show. Keeps this
        // test on the container path, where has_tints is actually computed.
        let untinted = serde_json::to_string(&diff_rows("- one\n- two", "* one\n* two")).unwrap();

        assert!(tinted.contains(r#""hasTints":true"#), "{tinted}");
        assert!(!untinted.contains(r#""hasTints""#), "{untinted}");
    }

    #[test]
    fn cr_only_line_endings_render_without_panic() {
        // comrak counts a lone \r as a line ending; str::lines() does not — an
        // unnormalized CR-only doc panics the source slice in extract_blocks.
        let rows = diff_rows("", "para one\r\rpara two");

        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(
            rows.iter().all(|r| matches!(r, DiffRow::Added { .. })),
            "{rows:?}"
        );
    }

    #[test]
    fn line_ending_only_difference_reports_whitespace_only() {
        let diff = diff_md("alpha\r\n\r\nbeta", "alpha\n\nbeta");

        assert!(
            diff.rows
                .iter()
                .all(|r| matches!(r, DiffRow::Unchanged { .. })),
            "{:?}",
            diff.rows
        );
        assert!(diff.whitespace_only, "{:?}", diff.rows);
    }

    #[test]
    fn rows_serialize_with_camel_case_span_fields() {
        let rows = diff_rows(
            "# Title\n\nold body\n\n- old item",
            "# Title\n\nnew body\n\ntail",
        );
        let json = serde_json::to_string(&rows).unwrap();
        for key in [
            r#""afterStart""#,
            r#""afterEnd""#,
            r#""beforeStart""#,
            r#""beforeEnd""#,
            r#""afterAnchor""#,
        ] {
            assert!(json.contains(key), "expected {key} in {json}");
        }
        assert!(
            !json.contains(r#""lines""#),
            "the block-count field is gone from the wire: {json}"
        );
    }

    #[test]
    fn frontmatter_only_change_marks_the_changed_value() {
        let before = "---\nname: doc\ndescription: old summary\n---\n\n# Body\n\nsame para";
        let after = "---\nname: doc\ndescription: new summary\n---\n\n# Body\n\nsame para";
        let rows = diff_rows(before, after);
        let DiffRow::Changed { after_html, .. } = &rows[0] else {
            panic!("front-matter table should be the first, changed block: {rows:?}");
        };
        assert!(
            after_html.contains("<table"),
            "front matter renders as a table: {after_html}"
        );
        assert!(
            after_html.contains("new summary")
                || after_html.contains(r#"<ins class="md-word-add">new</ins>"#),
            "shows the changed value: {after_html}"
        );
        assert_eq!(
            after_html.matches("md-word-add").count(),
            1,
            "only the changed field's value is marked added: {after_html}"
        );
        assert!(
            rows.iter()
                .skip(1)
                .all(|r| matches!(r, DiffRow::Unchanged { .. })),
            "the body is unchanged: {rows:?}"
        );
    }

    #[test]
    fn frontmatter_renders_as_a_key_value_table_with_nested_values_compacted() {
        let md =
            "---\nname: grill\nmetadata:\n  type: workflow\n  tags:\n    - a\n    - b\n---\n\nbody";
        let rows = diff_rows(md, md);
        let DiffRow::Unchanged { html, .. } = &rows[0] else {
            panic!("the front-matter table is the first block: {rows:?}");
        };
        assert!(html.contains("<table"), "renders as a table: {html}");
        assert!(html.contains("grill"), "scalar value shown: {html}");
        assert!(
            html.contains("type: workflow"),
            "nested map compacted inline: {html}"
        );
        assert!(
            html.contains("[a, b]"),
            "nested array compacted inline: {html}"
        );
    }

    #[test]
    fn invalid_frontmatter_yaml_is_suppressed_not_rendered_as_a_table() {
        let md = "---\nfoo: [1, 2\n---\n\n# Body\n\npara";
        let rows = diff_rows(md, md);
        let dump = rows.iter().fold(String::new(), |mut out, r| {
            let _ = write!(out, "{r:?}");
            out
        });
        assert!(
            !dump.contains("<table"),
            "invalid front matter falls back to suppression, not a broken table: {dump}"
        );
        assert!(
            rows.iter().all(|r| matches!(r, DiffRow::Unchanged { .. })),
            "only the unchanged body remains: {rows:?}"
        );
    }

    #[test]
    fn frontmatter_renders_as_nothing_not_prose() {
        let doc = "---\nname: grill\ndescription: >\n  Interview the user.\nmetadata:\n  trigger: an approach exists\n---\n\n# Grill\n\nBody text.";
        let html = render_markdown_html(doc, &no_rewrite);

        // With front_matter_delimiter set, comrak keeps the block out of the prose
        // body and renders nothing for it — no table, no `---` rule, no run-on
        // paragraph like "name: grill description:".
        assert!(!html.contains("<table>"), "no frontmatter table: {html}");
        assert!(!html.contains("<hr"), "no thematic break: {html}");
        assert!(
            !html.contains("name: grill"),
            "frontmatter must not leak as prose: {html}"
        );
        // The body still renders.
        assert!(html.contains("<h1>Grill</h1>"), "body heading kept: {html}");
    }

    #[test]
    fn document_without_frontmatter_is_unaffected() {
        let html = render_markdown_html("# Title\n\nbody", &no_rewrite);
        assert!(html.contains("<h1>Title</h1>"));
        assert!(!html.contains("<table>"), "no spurious table: {html}");
    }

    #[test]
    fn strips_raw_script() {
        let html = render_markdown_html("hi\n\n<script>alert(1)</script>", &no_rewrite);
        assert!(
            !html.contains("<script"),
            "raw <script> must be stripped: {html}"
        );
    }

    #[test]
    fn empties_dangerous_href() {
        let html = render_markdown_html("[click](javascript:alert(1))", &no_rewrite);
        assert!(
            !html.contains("javascript:"),
            "javascript: href must be neutralized: {html}"
        );
    }

    #[test]
    fn keeps_task_list_checkbox() {
        let html = render_markdown_html("- [x] done\n- [ ] todo", &no_rewrite);
        assert!(html.contains("<input"), "checkbox input kept: {html}");
        assert!(html.contains("type=\"checkbox\""), "checkbox type: {html}");
    }

    #[test]
    fn fence_emits_same_syn_classes_as_diff() {
        let html = render_markdown_html("```rust\nfn main() {}\n```", &no_rewrite);
        // The diff path highlights the identical code — both must tag `fn` as a keyword.
        let diff_tokens = syntax::highlight_line_tokens("fn main() {}", "rs");
        assert!(diff_tokens.iter().any(|t| t.scope == "syn-keyword"));
        assert!(
            html.contains("class=\"syn-keyword\""),
            "fence must emit syn-keyword like the diff path: {html}"
        );
    }

    #[test]
    fn fenced_object_keys_keep_their_class_after_sanitizing() {
        let html = render_markdown_html(
            "```typescript\nconst x = { fontSize: 15 };\n```",
            &no_rewrite,
        );
        assert!(
            html.contains(r#"<span class="syn-property">fontSize</span>"#),
            "{html}"
        );
    }

    #[test]
    fn unknown_fence_language_is_escaped_not_dropped() {
        let html = render_markdown_html("```notalang999\na < b && c\n```", &no_rewrite);
        assert!(html.contains("a &lt; b"), "content escaped + kept: {html}");
        assert!(
            !html.contains("syn-"),
            "no syntax spans for unknown lang: {html}"
        );
    }

    #[test]
    fn rewrites_scheme_less_image_url() {
        let rewrite = |url: &str| Some(format!("trunk-asset://head/{url}"));
        let html = render_markdown_html("![alt](img/logo.png)", &rewrite);
        assert!(
            html.contains("trunk-asset://head/img/logo.png"),
            "local image URL rewritten: {html}"
        );
    }

    #[test]
    fn a_rendered_image_names_its_repository_as_the_window_does() {
        let dir = tempfile::tempdir().unwrap();
        git2::Repository::init(dir.path()).unwrap();
        fs::write(dir.path().join("doc.md"), b"![logo](logo.png)\n").unwrap();
        let here = dir.path().to_string_lossy().to_string();
        let open = OpenRepos::from_iter([(here.clone(), dir.path().to_path_buf())]);

        let rows = render_markdown_diff_from_state(
            &here,
            "ssh://delta/r",
            "doc.md",
            None,
            &RevSpec::Index,
            &RevSpec::WorkingTree,
            false,
            3,
            &open,
        )
        .unwrap()
        .rows;

        let [DiffRow::Added { html, .. }] = rows.as_slice() else {
            panic!("one added row: {rows:?}");
        };
        assert!(
            html.contains(
                r#"src="trunk-asset://asset/?repo=ssh%3A%2F%2Fdelta%2Fr&amp;rev=working-tree&amp;path=logo.png""#
            ),
            "{html}"
        );
    }

    #[test]
    fn build_image_rewrite_resolves_local_and_leaves_remote() {
        let rewrite = build_image_rewrite("/repo", "docs/README.md", &RevSpec::Head);
        let local = rewrite("img/logo.png").expect("local image rewritten");
        assert!(local.contains("rev=head"), "rev token: {local}");
        assert!(
            local.contains("path=docs%2Fimg%2Flogo.png"),
            "resolved against the file's dir: {local}"
        );
        assert!(
            rewrite("https://ex.com/a.png").is_none(),
            "remote image left untouched"
        );
        assert!(rewrite("#anchor").is_none(), "anchor left untouched");
    }

    #[test]
    fn resolve_relative_normalizes_paths() {
        assert_eq!(
            resolve_relative("docs", "img/logo.png"),
            "docs/img/logo.png"
        );
        assert_eq!(resolve_relative("docs", "../assets/x.png"), "assets/x.png");
        assert_eq!(resolve_relative("", "logo.png"), "logo.png");
        assert_eq!(resolve_relative("docs", "/root.png"), "root.png");
    }

    #[test]
    fn has_url_scheme_detects_remote_and_local() {
        assert!(has_url_scheme("https://example.com/x.png"));
        assert!(has_url_scheme("data:image/png;base64,AAA"));
        assert!(!has_url_scheme("img/logo.png"));
        assert!(!has_url_scheme("../logo.png"));
    }

    #[test]
    fn an_asset_url_round_trips_spaces_and_slashes() {
        let uri = format!(
            "trunk-asset://asset/?repo={}&rev={}&path={}",
            pct_encode("/Users/me/my repo"),
            pct_encode("head"),
            pct_encode("docs/a b/c.png")
        );
        let Asset { repo, rev, path } = Asset::parse(&uri).unwrap();
        assert_eq!(repo, "/Users/me/my repo");
        assert_eq!(rev, RevSpec::Head);
        assert_eq!(path, "docs/a b/c.png");
    }

    #[test]
    fn an_asset_in_another_repository_is_the_same_file_at_the_same_revision() {
        let asset = Asset {
            repo: "ssh://delta/Users/me/my repo".into(),
            rev: RevSpec::Commit {
                oid: "abc123".into(),
            },
            path: "docs/a b/c.png".into(),
        };

        let there = Asset::parse(&asset.url_in("/Users/me/my repo")).unwrap();

        assert_eq!(
            there,
            Asset {
                repo: "/Users/me/my repo".into(),
                ..asset
            }
        );
    }

    #[test]
    fn an_asset_is_read_from_every_url_the_frontend_writes() {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../src/lib/asset-url-cases.json")).unwrap();

        for case in cases {
            let expected: RevSpec = serde_json::from_value(case["rev"].clone()).unwrap();

            let Asset { repo, rev, path } = Asset::parse(case["url"].as_str().unwrap()).unwrap();

            assert_eq!(
                (repo.as_str(), rev, path.as_str()),
                (
                    case["repo"].as_str().unwrap(),
                    expected,
                    case["path"].as_str().unwrap()
                ),
            );
        }
    }

    #[test]
    fn cache_put_bounds_the_map() {
        let mut map = HashMap::new();
        for i in 0..MARKDOWN_CACHE_CAP {
            cache_put(&mut map, format!("k{i}"), "html".to_string());
        }
        assert_eq!(map.len(), MARKDOWN_CACHE_CAP);
        // The next insert overflows → the cache is dropped and only the new entry remains.
        cache_put(&mut map, "overflow".to_string(), "html".to_string());
        assert_eq!(map.len(), 1);
        assert!(map.contains_key("overflow"));
    }

    #[test]
    fn mime_for_ext_maps_common_images() {
        assert_eq!(mime_for_ext("a/b.png"), "image/png");
        assert_eq!(mime_for_ext("x.JPG"), "image/jpeg");
        assert_eq!(mime_for_ext("s.svg"), "image/svg+xml");
        assert_eq!(mime_for_ext("scan.TIFF"), "image/tiff");
        assert_eq!(mime_for_ext("photo.heic"), "image/heic");
        assert_eq!(mime_for_ext("weird.xyz"), "application/octet-stream");
    }

    #[test]
    fn tokenize_keeps_multiattr_img_as_one_tag() {
        let tokens = tokenize(r#"<img src="x" alt="a b">"#);
        assert_eq!(
            tokens,
            vec![Token::Tag(r#"<img src="x" alt="a b">"#.to_string())],
            "a multi-attribute tag stays one atomic Tag token: {tokens:?}"
        );
    }

    #[test]
    fn tokenize_keeps_void_tag_atomic_and_splits_surrounding_text() {
        let tokens = tokenize("a<br>b c");
        assert_eq!(
            tokens,
            vec![
                Token::Word("a".to_string()),
                Token::Tag("<br>".to_string()),
                Token::Word("b".to_string()),
                Token::Space(" ".to_string()),
                Token::Word("c".to_string()),
            ],
            "void tag is one atom, text splits into word/space runs: {tokens:?}"
        );
    }

    #[test]
    fn tokenize_keeps_entity_inside_a_word_run() {
        let tokens = tokenize("a&amp;b &lt;");
        assert_eq!(
            tokens,
            vec![
                Token::Word("a&amp;b".to_string()),
                Token::Space(" ".to_string()),
                Token::Word("&lt;".to_string()),
            ],
            "an entity is opaque within its word run, never split on & or ;: {tokens:?}"
        );
    }

    #[test]
    fn tokenize_is_rejoinable_to_the_original() {
        let fragment =
            r#"<p>the <strong>quick</strong> <code>fox</code><br>&amp; <a href="x">jumps</a></p>"#;
        let rejoined: String = tokenize(fragment)
            .iter()
            .map(|t| match t {
                Token::Tag(s) | Token::Word(s) | Token::Space(s) => s.as_str(),
            })
            .collect();
        assert_eq!(
            rejoined, fragment,
            "tokens concatenate back to the original"
        );
    }

    #[test]
    fn merge_returns_none_over_size_cap() {
        let big = "lorem ipsum ".repeat(3000);
        let after = format!("{big} tail");
        assert!(
            html_token_merge(&big, &after).is_none(),
            "an oversized fragment falls back to block-level rather than word-diffing"
        );
    }

    #[test]
    fn merge_returns_none_on_full_rewrite() {
        assert!(
            html_token_merge("alpha beta gamma delta", "one two three four").is_none(),
            "a full rewrite (disjoint words) falls back rather than emitting confetti"
        );
    }

    #[test]
    fn merge_unbold_word_stays_balanced() {
        let merged = html_token_merge(
            "<strong>quick brown</strong>",
            "<strong>quick</strong> brown",
        )
        .expect("un-bolding a word merges, not None");
        assert!(is_tag_balanced(&merged), "output is tag-balanced: {merged}");
        assert!(
            merged.contains("<strong>quick</strong>"),
            "the still-bold word stays bold and unwrapped: {merged}"
        );
        assert!(
            merged.contains("md-word-delete") && merged.contains("md-word-add"),
            "the word whose formatting changed is shown as del+ins, not left plain: {merged}"
        );
    }

    #[test]
    fn merge_removed_inline_code_keeps_code_tag_inside_del() {
        let merged = html_token_merge("keep <code>foo</code> tail", "keep tail")
            .expect("removing an inline-code span merges, not None");
        assert!(is_tag_balanced(&merged), "output is tag-balanced: {merged}");
        assert!(
            merged.contains(r#"md-word-delete"><code>foo</code>"#),
            "the struck <code>foo</code> keeps its wrapper inside the del run: {merged}"
        );
    }

    #[test]
    fn merge_authored_strikethrough_not_tinted_as_deletion() {
        // comrak renders `~~gone~~` as a bare <del>; it is unchanged here, while
        // "here"→"there" is the real edit. The author's <del> must not gain a
        // diff class, and the diff's del must carry `md-word-delete`.
        let merged = html_token_merge("kept <del>gone</del> here", "kept <del>gone</del> there")
            .expect("merges, not None");
        assert!(is_tag_balanced(&merged), "output is tag-balanced: {merged}");
        assert!(
            merged.contains("<del>gone</del>"),
            "author strikethrough stays a bare <del>, never tinted as a deletion: {merged}"
        );
        assert!(
            merged.contains(r#"<del class="md-word-delete">here</del>"#)
                && merged.contains(r#"<ins class="md-word-add">there</ins>"#),
            "the real edit carries the md-word-* diff classes: {merged}"
        );
    }

    #[test]
    fn merge_returns_none_when_output_would_be_unbalanced() {
        assert!(
            html_token_merge("<em>dangling", "plain text").is_none(),
            "an unclosed inline tag falls back rather than emitting broken markup"
        );
        assert!(
            html_token_merge("ok", "a stray </strong> tag").is_none(),
            "a stray closing tag falls back too"
        );
    }

    #[test]
    fn balance_self_check_rejects_unbalanced_fragments() {
        assert!(
            !merged_is_balanced("<strong>x"),
            "unclosed open is unbalanced"
        );
        assert!(!merged_is_balanced("x</em>"), "stray close is unbalanced");
        assert!(
            merged_is_balanced(r#"<strong>x</strong> <del class="md-word-delete">y</del>"#),
            "well-nested tags (with a class) are balanced"
        );
    }

    #[test]
    fn leaves_remote_image_url_when_rewrite_declines() {
        let rewrite = |url: &str| {
            if url.starts_with("http") {
                None
            } else {
                Some(format!("trunk-asset://head/{url}"))
            }
        };
        let html = render_markdown_html("![alt](https://example.com/x.png)", &rewrite);
        assert!(
            html.contains("https://example.com/x.png"),
            "remote image untouched: {html}"
        );
    }
}
