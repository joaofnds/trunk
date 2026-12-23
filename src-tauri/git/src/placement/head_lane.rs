//! The line of history column 0 belongs to: HEAD's own ancestry and what continues it.

use std::collections::{HashMap, HashSet};

use git2::Oid;

use super::PlacementInput;

/// HEAD's own first-parent ancestry, newest first. The descent stops at a commit the map
/// does not describe, keeping the oid it stopped on — a shallow boundary and a root both
/// end the walk that way, and both belong to the chain.
pub(super) fn head_chain(input: &PlacementInput) -> HashSet<Oid> {
    let mut chain: HashSet<Oid> = HashSet::new();

    let Some(head_tip) = input.head_tip else {
        return chain;
    };

    let mut current = head_tip;
    let mut steps = 0usize;
    loop {
        chain.insert(current);

        let Some(&next) = input.parents.get(&current).and_then(|ps| ps.first()) else {
            return chain;
        };

        steps += 1;
        assert!(
            steps <= input.parents.len(),
            "placement: cycle in parent map at {current}"
        );
        current = next;
    }
}

/// The commits sitting directly above `head_tip` on the same first-parent line, newest
/// first, plus whether that chain is HEAD's tracked upstream.
///
/// The HEAD lane owns these as well as HEAD's ancestors, so a branch that is merely behind
/// renders as the straight line the DAG actually is. Several chains can continue `head_tip`
/// and only one holds the lane, in this order: the working tree while it is dirty, then the
/// tracked upstream, then whichever continuation the walk ordered first. The working tree
/// has no commits to place — the frontend draws it as the WIP row above `head_tip` — so when
/// it wins there is no extension at all and every real continuation forks right.
pub(super) fn head_lane_extension(input: &PlacementInput) -> (Vec<Oid>, bool) {
    if input.worktree_dirty {
        return (Vec::new(), false);
    }

    let Some(head_tip) = input.head_tip else {
        return (Vec::new(), false);
    };

    if let Some(upstream) = input.tracked_upstream
        && let Some(path) = first_parent_path_to(&input.parents, upstream, head_tip)
        && !path.is_empty()
        && !path.iter().any(|o| input.stashes.contains(o))
    {
        return (path, true);
    }

    let mut first_parent_children: HashMap<Oid, Vec<Oid>> = HashMap::new();
    // A stash hangs off its parent by first parent too, and it is not a continuation of that
    // branch — it has its own placement rules and must never take the lane.
    for &oid in rows_above(input, head_tip)
        .iter()
        .filter(|o| !input.stashes.contains(o))
    {
        if let Some(&parent) = input.parents.get(&oid).and_then(|ps| ps.first()) {
            first_parent_children.entry(parent).or_default().push(oid);
        }
    }

    let mut path = Vec::new();
    let mut current = head_tip;
    let mut steps = 0usize;
    while let Some(children) = first_parent_children.get(&current) {
        let Some(&next) = children.first() else { break };

        steps += 1;
        assert!(
            steps <= input.parents.len(),
            "placement: cycle in parent map at {current}"
        );
        path.push(next);
        current = next;
    }
    path.reverse();
    (path, false)
}

/// The rows that can continue `head_tip`: those the walk puts above it, since it lists every
/// child before its parents. A tip that is no row of its own, such as a stash's index commit
/// a detached HEAD points at, can still be continued by any row.
fn rows_above(input: &PlacementInput, head_tip: Oid) -> &[Oid] {
    let Some(row) = input.oids.iter().position(|&oid| oid == head_tip) else {
        return &input.oids;
    };
    &input.oids[..row]
}

/// The first-parent commits between `from` and `target`, newest first, or `None` when
/// `from` does not reach `target` by first parent at all.
fn first_parent_path_to(
    parents: &HashMap<Oid, Vec<Oid>>,
    from: Oid,
    target: Oid,
) -> Option<Vec<Oid>> {
    let mut path = Vec::new();
    let mut current = from;
    let mut steps = 0usize;
    loop {
        if current == target {
            return Some(path);
        }

        let &next = parents.get(&current)?.first()?;

        steps += 1;
        assert!(
            steps <= parents.len(),
            "placement: cycle in parent map at {current}"
        );
        path.push(current);
        current = next;
    }
}
