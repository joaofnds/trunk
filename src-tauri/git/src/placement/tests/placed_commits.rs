use git2::Oid;

use crate::placement::Layout;

pub(super) fn lane_of(layout: &Layout, commit: Oid) -> (usize, usize) {
    let placement = &layout.placements[&commit];

    (placement.column, placement.color_index)
}

pub(super) fn lane_claim_of(layout: &Layout, commit: Oid) -> Option<Oid> {
    layout.placements[&commit].lane_claim
}

/// One commit's whole edge list, in emission order, as `Kind(from->to)`. `EdgeType` has no
/// `PartialEq`, and asserting the list whole is what stops a second indistinguishable edge
/// from hiding a changed one.
pub(super) fn edge_kinds(layout: &Layout, commit: Oid) -> Vec<String> {
    layout.placements[&commit]
        .edges
        .iter()
        .map(|edge| {
            format!(
                "{:?}({}->{})",
                edge.edge_type, edge.from_column, edge.to_column
            )
        })
        .collect()
}
