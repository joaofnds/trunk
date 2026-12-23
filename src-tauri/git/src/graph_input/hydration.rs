use git2::Oid;

use super::{CommitFacts, GraphSource};
use crate::commit_id::CommitId;
use crate::placement;
use crate::types::{GraphCommit, GraphResult, RefLabel, RefType};

#[must_use]
pub fn layout(source: &GraphSource, offset: usize, limit: usize) -> GraphResult {
    let assigned = placement::assign_lanes(&source.placement);
    hydrate(source, &assigned, page_oids(source, offset, limit))
}

pub(super) fn page_oids(source: &GraphSource, offset: usize, limit: usize) -> &[Oid] {
    let oids = &source.placement.oids;
    &oids[offset.min(oids.len())..offset.saturating_add(limit).min(oids.len())]
}

pub(super) fn hydrate(
    source: &GraphSource,
    assigned: &placement::Layout,
    page_oids: &[Oid],
) -> GraphResult {
    GraphResult {
        commits: page_oids
            .iter()
            .map(|&oid| row(source, assigned, oid))
            .collect(),
        max_columns: assigned.max_columns,
    }
}

fn row(source: &GraphSource, assigned: &placement::Layout, oid: Oid) -> GraphCommit {
    let placed = &assigned.placements[&oid];
    let (color_index, is_stash) = (placed.color_index, placed.is_stash);
    let facts = commit_facts(source, oid);
    let parents = parent_list(source, oid);
    let is_merge = !is_stash && parents.len() >= 2;
    let mut refs = source.refs.get(&oid).cloned().unwrap_or_default();
    for label in &mut refs {
        label.color_index = color_index;
    }

    GraphCommit {
        oid: oid.to_string(),
        short_oid: CommitId::from(oid).short(),
        summary: facts.summary.clone(),
        body: facts.body.clone(),
        author_name: facts.author_name.clone(),
        author_email: facts.author_email.clone(),
        author_timestamp: facts.author_timestamp,
        parent_oids: shown_parents(parents, is_stash)
            .iter()
            .map(Oid::to_string)
            .collect(),
        column: placed.column,
        color_index,
        edges: placed.edges.clone(),
        is_head: refs.iter().any(|label| label.is_head),
        refs,
        is_merge,
        is_branch_tip: placed.is_branch_tip,
        is_stash,
        in_head_chain: assigned.head_chain.contains(&oid),
        // Recoloured to this row's lane like the row's own refs above: the name is drawn
        // on the line it names, so it has to be that line's colour rather than whichever
        // one the ref carried when it was captured.
        lane_ref: lane_ref(source, placed.lane_claim).map(|label| RefLabel {
            color_index,
            ..label
        }),
    }
}

/// A stash's own parent, the commit it was made on. Its others hold its index and its
/// untracked files, and are no rows of the graph.
fn shown_parents(parents: &[Oid], is_stash: bool) -> &[Oid] {
    if is_stash {
        &parents[..parents.len().min(1)]
    } else {
        parents
    }
}

pub(super) fn commit_facts(source: &GraphSource, oid: Oid) -> &CommitFacts {
    source
        .commits
        .get(&oid)
        .unwrap_or_else(|| panic!("graph_input: no commit facts for {oid}"))
}

fn parent_list(source: &GraphSource, oid: Oid) -> &[Oid] {
    source
        .placement
        .parents
        .get(&oid)
        .unwrap_or_else(|| panic!("graph_input: no parent list for {oid}"))
}

/// The ref naming the lane `claim` opened, or `None` when nothing points at that commit.
///
/// Resolved against the whole walk rather than the page, which is what lets a row name a
/// lane whose tip has not been paged in yet.
fn lane_ref(source: &GraphSource, claim: Option<Oid>) -> Option<RefLabel> {
    source
        .refs
        .get(&claim?)?
        .iter()
        .min_by_key(|label| ref_rank(label))
        .cloned()
}

/// Ref precedence when one commit carries several, matching the frontend's `sortRefs` so a
/// lane's name and the pill on its tip are always the same ref: HEAD first, then local
/// branch, tag, stash, remote branch.
fn ref_rank(label: &RefLabel) -> (u8, u8) {
    let by_type = match label.ref_type {
        RefType::LocalBranch => 0,
        RefType::Tag => 1,
        RefType::Stash => 2,
        RefType::RemoteBranch => 3,
    };

    (u8::from(!label.is_head), by_type)
}

#[cfg(test)]
mod tests;
