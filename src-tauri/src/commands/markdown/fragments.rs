use super::blocks::{Block, Leaf};
use super::folding::{DirtyLines, Side, drop_leaves, leaves_to_keep};
use super::legibility::{has_word_mark, marks_point_at_words, tinted, visible};
use super::word_merge::{html_token_merge, leaf_word_merge, strip_asset_rev};
use crate::markup::Markup;

/// comrak's standalone render of a table row carries the section tag the row
/// would open or close in its table — `<thead>…</thead>` around a header
/// row, an unclosed `<tbody>` before the first body row. The leaf itself is
/// the `<tr>`; the section belongs to the container and would nest or dangle
/// if spliced.
pub(super) fn strip_table_section(raw: &str) -> &str {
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
/// operated on the container.
pub(super) fn element_span(
    sourcepos_html: &str,
    tag: &str,
    sourcepos: &str,
) -> Option<(usize, usize)> {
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
pub(super) struct ChangedFragments {
    pub(super) before_html: Markup,
    pub(super) after_html: Markup,
    pub(super) merged_html: Option<Markup>,
    /// The folded copies for hunk mode — the merged copy for inline, the two
    /// tinted column fragments for split, each with a `rendered-fold-note`
    /// marker element spliced in at every gap a fold left. `None` for
    /// single-leaf blocks and containers with nothing to fold.
    pub(super) hunk_merged_html: Option<Markup>,
    pub(super) hunk_before_html: Option<Markup>,
    pub(super) hunk_after_html: Option<Markup>,
    pub(super) has_tints: bool,
    pub(super) renders_identically: bool,
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(super) fn changed_fragments(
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
    let before_html = Markup::sanitized(&tint_leaves(&before_frag, &before_tints));
    let after_html = Markup::sanitized(&tint_leaves(&after_frag, &after_tints));
    ChangedFragments {
        // Read off the SHIPPED fragments, never off the tint list: a tint that
        // was pushed but never landed (an element the lookup could not find, or
        // a class sanitize stripped) would otherwise have the row claim a mark
        // it does not carry. The frontend drops the block wash on this flag and
        // `illegible_rows` trusts it, so a false claim leaves the reader nothing
        // and the gate blind to it.
        has_tints: tinted(&before_html) || tinted(&after_html) || word_marked,
        before_html,
        after_html,
        merged_html: merged_raw.as_deref().map(Markup::sanitized),
        hunk_merged_html: folded_merged.as_ref().map(|(f, _)| Markup::sanitized(f)),
        hunk_before_html: folded_before.as_ref().map(|(f, _)| Markup::sanitized(f)),
        hunk_after_html: folded_after.as_ref().map(|(f, _)| Markup::sanitized(f)),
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
        .map(|m| Markup::sanitized(&m));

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
            .map(|(b, a)| (Markup::sanitized(&b), Markup::sanitized(&a)))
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
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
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
/// downstream marks it.
///
/// Asks what the READER sees, via `renders_same`, not whether the html
/// strings differ. Two reasons the strings differ without the render doing so:
/// a source reflow moves newlines inside the leaf, which HTML collapses when
/// it displays them; and an asset URL carries the rev of the side that
/// rendered it, so an untouched image differs across sides.
pub(super) fn markup_only_change(before: &Leaf, after: &Leaf) -> bool {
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
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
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
/// a copy with no mark while `has_tints` still claimed one.
fn tint_leaves(sourcepos_html: &str, tints: &[(&str, &str, &str)]) -> String {
    let mut out = sourcepos_html.to_string();
    for (tag, sourcepos, class) in tints {
        let needle = format!("<{tag} data-sourcepos=\"{sourcepos}\"");
        let replacement = format!("<{tag} class=\"{class}\" data-sourcepos=\"{sourcepos}\"");
        out = out.replacen(&needle, &replacement, 1);
    }
    out
}
