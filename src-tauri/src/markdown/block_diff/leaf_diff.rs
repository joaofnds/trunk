use super::super::blocks::{Container, Leaf};
use super::super::legibility::{marks_point_at_words, visible};
use super::super::word_merge::{leaf_word_merge, strip_asset_rev};
use super::lines::Side;

pub(super) struct LeafDiff<'a> {
    pub(super) before: &'a Container,
    pub(super) after: &'a Container,
    pub(super) ops: Vec<similar::DiffOp>,
    pub(super) changes: Vec<LeafChange>,
}

#[derive(Clone, Copy)]
pub(super) enum LeafChange {
    /// Reads the same on both sides, with no word a mark could point at: a task that was
    /// ticked, or an item that is bold as a whole.
    Restyled {
        before: usize,
        after: usize,
    },
    Edited {
        before: usize,
        after: usize,
    },
    /// From in front of the after side's leaf `at`.
    Removed {
        before: usize,
        at: usize,
    },
    Added {
        after: usize,
    },
}

impl LeafChange {
    pub(super) const fn leaf(self, side: Side) -> Option<usize> {
        match (self, side) {
            (
                Self::Restyled { before, .. }
                | Self::Edited { before, .. }
                | Self::Removed { before, .. },
                Side::Before,
            ) => Some(before),
            (
                Self::Restyled { after, .. } | Self::Edited { after, .. } | Self::Added { after },
                Side::After,
            ) => Some(after),
            (Self::Removed { .. }, Side::After) | (Self::Added { .. }, Side::Before) => None,
        }
    }
}

impl<'a> LeafDiff<'a> {
    pub(super) fn new(before: &'a Container, after: &'a Container) -> Self {
        let signatures = |container: &'a Container| -> Vec<&'a str> {
            container
                .leaves
                .iter()
                .map(|leaf| leaf.signature.as_str())
                .collect()
        };

        let ops = similar::capture_diff_slices(
            similar::Algorithm::Myers,
            &signatures(before),
            &signatures(after),
        );

        Self {
            changes: changes(before, after, &ops),
            before,
            after,
            ops,
        }
    }
}

fn changes(before: &Container, after: &Container, ops: &[similar::DiffOp]) -> Vec<LeafChange> {
    let mut changes = Vec::new();
    for op in ops {
        let (old, new) = (op.old_range(), op.new_range());
        let pairs = old.clone().zip(new.clone());
        if matches!(op, similar::DiffOp::Equal { .. }) {
            changes.extend(
                pairs
                    .filter(|&(old, new)| {
                        markup_only_change(&before.leaves[old], &after.leaves[new])
                    })
                    .map(|(old, new)| {
                        if marks_its_words(&before.leaves[old], &after.leaves[new]) {
                            LeafChange::Edited {
                                before: old,
                                after: new,
                            }
                        } else {
                            LeafChange::Restyled {
                                before: old,
                                after: new,
                            }
                        }
                    }),
            );
            continue;
        }

        let paired = old.len().min(new.len());
        changes.extend(pairs.map(|(before, after)| LeafChange::Edited { before, after }));
        changes.extend(old.skip(paired).map(|before| LeafChange::Removed {
            before,
            at: new.end,
        }));
        changes.extend(new.skip(paired).map(|after| LeafChange::Added { after }));
    }

    changes
}

/// Asks what the reader sees rather than whether the HTML differs. A reflow moves
/// newlines HTML collapses when it displays them, and an asset URL names the revision
/// that rendered it, so an untouched image differs across sides.
fn markup_only_change(before: &Leaf, after: &Leaf) -> bool {
    !renders_same(
        &strip_asset_rev(&before.unsanitized_html),
        &strip_asset_rev(&after.unsanitized_html),
    )
}

fn marks_its_words(before: &Leaf, after: &Leaf) -> bool {
    leaf_word_merge(&before.unsanitized_html, &after.unsanitized_html)
        .is_some_and(|(before, after)| marks_point_at_words(&before, &after))
}

/// The elements count, or a phrase that lost its bold would read as identical.
pub(super) fn renders_same(before_html: &str, after_html: &str) -> bool {
    visible(before_html) == visible(after_html) && tags(before_html).eq(tags(after_html))
}

fn tags(html: &str) -> impl Iterator<Item = &str> {
    html.split('<')
        .skip(1)
        .filter_map(|rest| rest.find('>').map(|close| &rest[..close]))
}
