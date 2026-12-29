use super::super::blocks::{Block, Container, Content};
use super::super::legibility::marks_point_at_words;
use super::super::mark::Mark;
use super::super::word_merge::{html_token_merge, leaf_word_merge};
use super::code_copies::code_copies;
use super::container_copy::ContainerCopy;
use super::copies::Copies;
use super::folding::Window;
use super::leaf_diff::{LeafChange, LeafDiff, renders_same};
use super::lines::{Side, Sides};
use super::{MarkdownRow, View};
use crate::markup::Markup;
use crate::word_spans::WordDiffBudget;

pub(super) fn changed_row(
    before: &Block,
    after: &Block,
    view: &View<'_>,
    words: &mut WordDiffBudget<'_>,
) -> MarkdownRow {
    let renders_identically = reads_the_same(before, after);
    let copies = match (&before.content, &after.content) {
        (Content::Leaves(old), Content::Leaves(new)) => container_copies(old, new, &view.window),
        (
            Content::Whole {
                unsanitized_html: old,
            },
            Content::Whole {
                unsanitized_html: new,
            },
        ) if !holds_a_fence(old) && !holds_a_fence(new) => {
            whole_copies(before, after, old, new, renders_identically)
        }
        (Content::Code(old), Content::Code(new)) => {
            code_copies(old, new, view, words).unwrap_or_else(|| Copies::plain(before, after))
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

/// Whitespace is part of what code says, and nowhere else.
fn reads_the_same(before: &Block, after: &Block) -> bool {
    let is_the_same_code = match (&before.content, &after.content) {
        (Content::Code(old), Content::Code(new)) => old.text == new.text,
        _ => true,
    };

    is_the_same_code && renders_same(&before.html, &after.html)
}

/// A fence inside a quote never takes word marks, since one would split the highlighted
/// `<code>` around it.
fn holds_a_fence(unsanitized_html: &str) -> bool {
    unsanitized_html.contains("<pre>")
}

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

fn columns<'a>(diff: &LeafDiff<'a>) -> Sides<ContainerCopy<'a>> {
    let mut old = ContainerCopy::of(diff.before);
    let mut new = ContainerCopy::of(diff.after);
    for change in &diff.changes {
        match *change {
            LeafChange::Restyled { before, after } => {
                old.tint(before, Mark::Removed);
                new.tint(after, Mark::Added);
            }
            LeafChange::Edited { before, after } => {
                let marked = leaf_word_merge(
                    &diff.before.leaves[before].unsanitized_html,
                    &diff.after.leaves[after].unsanitized_html,
                )
                .filter(|(was, is)| old.can_mark(before, was) && new.can_mark(after, is));
                if let Some((was, is)) = marked {
                    old.mark(before, was);
                    new.mark(after, is);
                } else {
                    old.tint(before, Mark::Removed);
                    new.tint(after, Mark::Added);
                }
            }
            LeafChange::Removed { before, .. } => old.tint(before, Mark::Removed),
            LeafChange::Added { after } => new.tint(after, Mark::Added),
        }
    }

    Sides {
        before: old,
        after: new,
    }
}

fn merged<'a>(diff: &LeafDiff<'a>) -> Option<ContainerCopy<'a>> {
    if hides_new_numbering(diff) {
        return None;
    }

    let mut copy = ContainerCopy::of(diff.after);
    for change in &diff.changes {
        match *change {
            LeafChange::Added { after } => copy.tint(after, Mark::Added),
            LeafChange::Restyled { before, after } => {
                copy.insert_removed(&diff.before.leaves[before], after)?;
                copy.tint(after, Mark::Added);
            }
            LeafChange::Removed { before, at } => {
                copy.insert_removed(&diff.before.leaves[before], at)?;
            }
            LeafChange::Edited { before, after } => {
                let old = &diff.before.leaves[before];
                if let Some(marked) = html_token_merge(
                    &old.unsanitized_html,
                    &diff.after.leaves[after].unsanitized_html,
                ) {
                    if !copy.can_mark(after, &marked) {
                        return None;
                    }

                    copy.mark(after, marked);
                } else {
                    copy.insert_removed(old, after)?;
                    copy.tint(after, Mark::Added);
                }
            }
        }
    }

    Some(copy)
}

/// One list shows either its bullets or its numbers. Numbers that only moved up or down
/// are told by the item added or removed above them, and by nothing when no item changed.
fn hides_new_numbering(diff: &LeafDiff<'_>) -> bool {
    let first_number = |list: &Container| list.leaves.first().and_then(|item| item.list_number);
    let (before, after) = (first_number(diff.before), first_number(diff.after));
    let swaps_bullets_and_numbers = before.is_some() != after.is_some();

    swaps_bullets_and_numbers || (before != after && diff.changes.is_empty())
}
