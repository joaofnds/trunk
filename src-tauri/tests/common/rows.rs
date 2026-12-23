//! What a laid-out graph shows on its rows, in the order it draws them.

use git2::Oid;
use trunk_git::graph_input::{GraphSource, layout};
use trunk_git::types::{GraphCommit, GraphResult};

pub fn every_row(source: &GraphSource) -> GraphResult {
    layout(source, 0, usize::MAX)
}

pub fn commits(graph: &GraphResult) -> Vec<Oid> {
    graph
        .commits
        .iter()
        .map(|row| Oid::from_str(&row.oid).expect("a row carries its commit's id"))
        .collect()
}

pub fn pills(row: &GraphCommit) -> Vec<&str> {
    row.refs
        .iter()
        .map(|label| label.short_name.as_str())
        .collect()
}

/// The ref naming the lane the row sits in.
pub fn lane_name(row: &GraphCommit) -> Option<&str> {
    row.lane_ref.as_ref().map(|label| label.short_name.as_str())
}

pub fn lane_names(graph: &GraphResult) -> Vec<Option<&str>> {
    graph.commits.iter().map(lane_name).collect()
}
