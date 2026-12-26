use crate::graph_layout::{EdgeType, GraphCommit};

pub(super) fn edges_of(commit: &GraphCommit) -> Vec<(EdgeType, usize, usize)> {
    commit
        .edges
        .iter()
        .map(|e| (e.edge_type.clone(), e.from_column, e.to_column))
        .collect()
}
