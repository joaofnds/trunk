use std::collections::HashSet;

use super::blocks::Leaf;
use super::fragments::{element_span, markup_only_change};
use crate::markup::FOLD_NOTE_CLASS;

/// Which side of the leaf diff a fold is reading. The two are mirrors: each
/// asks for the ranges an op touched on its own side, and tests leaves against
/// that side's dirty-line set from `dirty_lines`.
#[derive(Clone, Copy)]
pub(super) enum Side {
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
pub(super) struct DirtyLines<'a> {
    pub(super) before: &'a HashSet<u32>,
    pub(super) after: &'a HashSet<u32>,
}

impl DirtyLines<'_> {
    pub(super) const fn for_side(&self, side: Side) -> &HashSet<u32> {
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
pub(super) fn leaves_to_keep(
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
/// change shows a note at each gap. A leaf whose element cannot
/// be located — the merge rewrote it and stripped its sourcepos — is left in
/// place: degrading to a longer copy beats corrupting the fragment.
pub(super) fn drop_leaves(frag: &str, leaves: &[Leaf], keep: &[bool]) -> Option<(String, u32)> {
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
