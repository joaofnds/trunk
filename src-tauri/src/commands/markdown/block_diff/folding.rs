//! Which parts of a changed container stay in hunk mode.

use super::leaf_diff::LeafDiff;
use super::lines::{ChangedLines, Side, Sides};

/// The part of a changed container hunk mode shows: what lies within
/// `context_lines` of a changed line.
pub(super) struct Window<'a> {
    pub(super) changed: &'a Sides<ChangedLines>,
    pub(super) context_lines: u32,
}

impl Window<'_> {
    /// Which leaves of one side stay visible, or `None` when there is nothing to
    /// fold: every leaf stays, or none would.
    ///
    /// The distance is in source lines, never leaves, since a run of one-line items
    /// can sit closer to a change than its twenty-line neighbour. Two kinds of leaf
    /// stay whatever the distance. A leaf marked as changed is one, since it need not
    /// be on a changed line: an edit can touch its markup alone, and among repeated
    /// lines the two diffs can disagree about which one is new. The neighbours of a
    /// leaf that exists only on the other side are the other, since they say where it
    /// was.
    pub(super) fn leaves_kept(&self, diff: &LeafDiff<'_>, side: Side) -> Option<Vec<bool>> {
        let leaves = match side {
            Side::Before => &diff.before.leaves,
            Side::After => &diff.after.leaves,
        };
        let changed = self.changed.on(side);
        let mut keep: Vec<bool> = leaves
            .iter()
            .map(|leaf| changed.distance(leaf.start_line, leaf.end_line) <= self.context_lines)
            .collect();

        for leaf in diff.changes.iter().filter_map(|change| change.leaf(side)) {
            keep[leaf] = true;
        }
        for op in &diff.ops {
            let own = match side {
                Side::Before => op.old_range(),
                Side::After => op.new_range(),
            };
            if own.is_empty() {
                let at = own.start.min(keep.len() - 1);
                let end = keep.len().min(at + 2);
                keep[at.saturating_sub(1)..end].fill(true);
            }
        }

        (keep.contains(&true) && keep.contains(&false)).then_some(keep)
    }
}

#[cfg(test)]
mod tests;
