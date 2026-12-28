use super::leaf_diff::LeafDiff;
use super::lines::{ChangedLines, Side, Sides};

pub(super) struct Window<'a> {
    pub(super) changed: &'a Sides<ChangedLines>,
    pub(super) context_lines: u32,
}

impl Window<'_> {
    /// `None` when every leaf stays, or none would but a table's header row, which always
    /// stays to name the columns of the rows that do. The distance is in source lines,
    /// never leaves, since a run of one-line items can sit closer to a change than its
    /// twenty-line neighbour.
    ///
    /// A leaf marked as changed stays whatever the distance, since an edit can touch its
    /// markup alone. So do the neighbours of a leaf that exists only on the other side,
    /// since they say where it was.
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

        if !keep.contains(&true) {
            return None;
        }

        for (keep, leaf) in keep.iter_mut().zip(leaves) {
            *keep |= leaf.is_table_header;
        }

        keep.contains(&false).then_some(keep)
    }
}

#[cfg(test)]
mod tests;
