use crate::graph_layout::{EdgeType, GraphCommit};

pub(super) fn edges_of(commit: &GraphCommit) -> Vec<(EdgeType, usize, usize)> {
    commit
        .edges
        .iter()
        .map(|edge| (edge.edge_type.clone(), edge.from_column, edge.to_column))
        .collect()
}
