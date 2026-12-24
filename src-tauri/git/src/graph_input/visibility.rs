use std::collections::HashSet;
use std::sync::Arc;

use git2::Oid;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::GraphSource;
use crate::oid_map::{OidMap, OidSet};
use crate::placement::PlacementInput;
use crate::types::RefLabel;

/// Which refs the user has hidden from the graph, as the frontend states it. Empty means
/// everything is visible, which is what a repository with no stored preference gets.
///
/// Every hidden thing is named here individually. The sidebar's section and remote toggles
/// are bulk actions over the rows they cover, not rules of their own, so a ref is hidden if
/// and only if it appears in one of these sets. Holding the group state separately let a row
/// be hidden by a rule its own eye did not show, which is the defect this shape removes
/// (João, 2026-09-02).
///
/// HEAD's own branch is never hidden: column 0, the WIP row and the head-lane extension all
/// assume `head_tip` is in the walk.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
pub struct RefVisibility {
    /// Full ref names, as `RefLabel::name` carries them.
    pub hidden_refs: HashSet<String>,
    /// Stash commit OIDs in hex. A stash has no stable name, so it is keyed by its commit.
    pub hidden_stashes: HashSet<String>,
}

impl RefVisibility {
    #[must_use]
    pub(crate) fn is_empty(&self) -> bool {
        self.hidden_refs.is_empty() && self.hidden_stashes.is_empty()
    }

    fn hides(&self, label: &RefLabel) -> bool {
        !label.is_head && self.hidden_refs.contains(&label.name)
    }

    fn hides_stash(&self, oid: Oid) -> bool {
        self.hidden_stashes.contains(&oid.to_string())
    }
}

/// The pure stage between capture and placement: drop the hidden labels, then drop every
/// commit only they reached.
///
/// The roots are the commits the surviving labels point at, plus the visible stashes and
/// `head_tip`, which is in the walk whatever the refs say — hiding HEAD's branch is refused
/// at the label, and column 0, the WIP row and the head-lane extension all assume its tip.
///
/// `tracked_upstream` is deliberately **not** a root. It is usually named by a remote ref,
/// and hiding that ref has to drop the commits only it reached, which is the whole feature.
/// The upstream chain stays in `parents` regardless, so `head_lane_extension` can still walk
/// it: a parent list is a lookup, not a row.
///
/// Reachability is a pass over `PlacementInput::parents`, which carries a full parent list
/// for every walk member, so no repository is read here.
///
/// The surviving OIDs keep the capture's order. A subsequence of a topological order is
/// still topological over an ancestor-closed subset, so placement sees the walk it expects.
#[must_use]
pub(crate) fn apply_visibility(source: &GraphSource, visibility: &RefVisibility) -> GraphSource {
    if visibility.is_empty() {
        return source.clone();
    }

    let mut refs = visible_refs(&source.refs, visibility);
    let mut stash_order = source.stash_order.clone();
    stash_order.retain(|&oid| !visibility.hides_stash(oid));

    let mut roots: Vec<Oid> = refs.keys().copied().collect();
    roots.extend(&stash_order);
    roots.extend(source.placement.head_tip);
    let reachable = reachable_from(&source.placement, &roots);

    refs.retain(|oid, _| reachable.contains(oid));
    stash_order.retain(|oid| reachable.contains(oid));

    GraphSource {
        placement: narrowed_to(&source.placement, &reachable),
        commits: source
            .commits
            .iter()
            .filter(|(oid, _)| reachable.contains(oid))
            .map(|(&oid, facts)| (oid, Arc::clone(facts)))
            .collect(),
        refs,
        stash_order,
    }
}

/// The labels `visibility` leaves, less every commit it leaves none on.
fn visible_refs(refs: &OidMap<Vec<RefLabel>>, visibility: &RefVisibility) -> OidMap<Vec<RefLabel>> {
    let mut visible = OidMap::default();
    for (&oid, labels) in refs {
        let kept: Vec<RefLabel> = labels
            .iter()
            .filter(|label| !visibility.hides(label))
            .cloned()
            .collect();
        if !kept.is_empty() {
            visible.insert(oid, kept);
        }
    }

    visible
}

/// `placement` with the rows in `reachable` alone. It keeps every parent list the capture
/// carried, the chains above `head_tip` and `tracked_upstream` past the walk's own edge
/// included, because `head_lane_extension` follows the upstream chain beyond the rows.
fn narrowed_to(placement: &PlacementInput, reachable: &OidSet) -> PlacementInput {
    let kept = |oid: &&Oid| reachable.contains(*oid);

    PlacementInput {
        oids: placement.oids.iter().filter(kept).copied().collect(),
        parents: placement.parents.clone(),
        stashes: placement.stashes.iter().filter(kept).copied().collect(),
        head_tip: placement.head_tip,
        tracked_upstream: placement.tracked_upstream,
        worktree_dirty: placement.worktree_dirty,
    }
}

/// Every OID reachable from `roots` through `parents`, roots included.
///
/// A parent absent from the map is a walk edge, not a defect: `parent_map` closes the
/// first-parent chains above `head_tip` and `tracked_upstream` past the walk, and every
/// other list stops at whatever the walk reached. Descending into one and keeping it is what
/// preserves those chains for the head lane's extension.
fn reachable_from(placement: &PlacementInput, roots: &[Oid]) -> OidSet {
    let mut seen = OidSet::default();
    let mut stack: Vec<Oid> = Vec::new();

    for &root in roots {
        if placement.parents.contains_key(&root) && seen.insert(root) {
            stack.push(root);
        }
    }

    while let Some(oid) = stack.pop() {
        let Some(parents) = placement.parents.get(&oid) else {
            continue;
        };
        for &parent in parents {
            if placement.parents.contains_key(&parent) && seen.insert(parent) {
                stack.push(parent);
            }
        }
    }

    seen
}

#[cfg(test)]
mod tests;
