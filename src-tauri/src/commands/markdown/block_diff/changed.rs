//! The row of a block that changed.

use super::super::blocks::{Block, Container, Content};
use super::super::legibility::{has_word_mark, marks_point_at_words, tinted};
use super::super::word_merge::{html_token_merge, leaf_word_merge};
use super::MarkdownRow;
use super::container_copy::{ContainerCopy, Tint};
use super::folding::Window;
use super::leaf_diff::{LeafChange, LeafDiff, renders_same};
use super::lines::{Side, Sides};
use crate::markup::Markup;

pub(super) fn changed_row(before: &Block, after: &Block, window: &Window<'_>) -> MarkdownRow {
    let renders_identically = renders_same(&before.html, &after.html);
    let copies = match (&before.content, &after.content) {
        (Content::Leaves(old), Content::Leaves(new)) => container_copies(old, new, window),
        (Content::Whole { raw_html: old }, Content::Whole { raw_html: new })
            if !holds_a_fence(before, old) && !holds_a_fence(after, new) =>
        {
            whole_copies(before, after, old, new, renders_identically)
        }
        _ => Copies::plain(before, after),
    };

    MarkdownRow::Changed {
        has_tints: copies.has_tints(),
        before_html: copies.before,
        after_html: copies.after,
        merged_html: copies.merged,
        hunk_merged_html: copies.hunk_merged,
        hunk_before_html: copies.hunk_before,
        hunk_after_html: copies.hunk_after,
        renders_identically,
        before_span: [before.start_line, before.end_line],
        after_start: after.start_line,
        after_end: after.end_line,
    }
}

/// The copies of a changed block each view shows.
struct Copies {
    before: Markup,
    after: Markup,
    merged: Option<Markup>,
    hunk_merged: Option<Markup>,
    hunk_before: Option<Markup>,
    hunk_after: Option<Markup>,
}

impl Copies {
    /// The two sides with nothing marked, which the view shows as a washed pair.
    fn plain(before: &Block, after: &Block) -> Self {
        Self {
            before: before.html.clone(),
            after: after.html.clone(),
            merged: None,
            hunk_merged: None,
            hunk_before: None,
            hunk_after: None,
        }
    }

    /// Whether either side points at what changed. Read off the copies as they
    /// ship, never off what was asked for: a mark the sanitizer stripped would have
    /// the row drop its wash and show the reader nothing.
    fn has_tints(&self) -> bool {
        [&self.before, &self.after]
            .into_iter()
            .any(|html| tinted(html) || has_word_mark(html))
    }
}

/// Whether the block holds a code fence, which never takes word marks: one would
/// split the highlighted `<code>` around it. The kind alone misses a fence inside
/// a quote.
fn holds_a_fence(block: &Block, raw_html: &str) -> bool {
    block.kind == "code_block" || raw_html.contains("<pre>")
}

/// A block with no rows or items inside, its changed words marked where a guard
/// does not refuse them.
fn whole_copies(
    before: &Block,
    after: &Block,
    before_raw: &str,
    after_raw: &str,
    renders_identically: bool,
) -> Copies {
    let merged = html_token_merge(before_raw, after_raw).map(|html| Markup::sanitized(&html));
    let plain = Copies {
        merged,
        ..Copies::plain(before, after)
    };
    // A reflow's moved line break still pairs as a changed run holding a word, and
    // the columns would mark a word the reader can see did not change.
    if renders_identically {
        return plain;
    }

    let Some((before, after)) = leaf_word_merge(before_raw, after_raw) else {
        return plain;
    };

    let (before, after) = (Markup::sanitized(&before), Markup::sanitized(&after));
    if !marks_point_at_words(&before, &after) {
        return plain;
    }

    Copies {
        before,
        after,
        ..plain
    }
}

/// A table or a list, with the rows or items that changed pointed at.
fn container_copies(before: &Container, after: &Container, window: &Window<'_>) -> Copies {
    let diff = LeafDiff::new(before, after);
    let columns = columns(&diff);
    let merged = merged(&diff);
    let kept = Sides {
        before: window.leaves_kept(&diff, Side::Before),
        after: window.leaves_kept(&diff, Side::After),
    };
    let fold = |copy: &ContainerCopy<'_>, kept: &Option<Vec<bool>>| {
        kept.as_deref()
            .and_then(|kept| copy.folded(kept))
            .map(|html| Markup::sanitized(&html))
    };

    Copies {
        before: Markup::sanitized(&columns.before.whole()),
        after: Markup::sanitized(&columns.after.whole()),
        merged: merged.as_ref().map(|copy| Markup::sanitized(&copy.whole())),
        // The merged copy is laid out as the after side is.
        hunk_merged: merged.and_then(|copy| fold(&copy, &kept.after)),
        hunk_before: fold(&columns.before, &kept.before),
        hunk_after: fold(&columns.after, &kept.after),
    }
}

/// The two sides, each showing what it lost or gained. An edited leaf has its
/// words marked in both, or is tinted whole in both.
fn columns<'a>(diff: &LeafDiff<'a>) -> Sides<ContainerCopy<'a>> {
    let mut old = ContainerCopy::of(diff.before);
    let mut new = ContainerCopy::of(diff.after);
    for change in &diff.changes {
        match *change {
            LeafChange::Restyled { before, after } => {
                old.tint(before, Tint::Removed);
                new.tint(after, Tint::Added);
            }
            LeafChange::Edited { before, after } => {
                let marked = leaf_word_merge(
                    &diff.before.leaves[before].raw_html,
                    &diff.after.leaves[after].raw_html,
                )
                .filter(|(was, is)| old.can_mark(before, was) && new.can_mark(after, is));
                if let Some((was, is)) = marked {
                    old.mark(before, was);
                    new.mark(after, is);
                } else {
                    old.tint(before, Tint::Removed);
                    new.tint(after, Tint::Added);
                }
            }
            LeafChange::Removed { before, .. } => old.tint(before, Tint::Removed),
            LeafChange::Added { after } => new.tint(after, Tint::Added),
        }
    }

    Sides {
        before: old,
        after: new,
    }
}

/// The after side with the removed leaves put back, or `None` where one has no
/// place in it.
fn merged<'a>(diff: &LeafDiff<'a>) -> Option<ContainerCopy<'a>> {
    let mut copy = ContainerCopy::of(diff.after);
    for change in &diff.changes {
        match *change {
            LeafChange::Restyled { after, .. } | LeafChange::Added { after } => {
                copy.tint(after, Tint::Added);
            }
            LeafChange::Removed { before, at } => {
                copy.insert_removed(&diff.before.leaves[before], at)?;
            }
            LeafChange::Edited { before, after } => {
                let old = &diff.before.leaves[before];
                if let Some(marked) =
                    html_token_merge(&old.raw_html, &diff.after.leaves[after].raw_html)
                {
                    if !copy.can_mark(after, &marked) {
                        return None;
                    }

                    copy.mark(after, marked);
                } else {
                    copy.insert_removed(old, after)?;
                    copy.tint(after, Tint::Added);
                }
            }
        }
    }

    Some(copy)
}
