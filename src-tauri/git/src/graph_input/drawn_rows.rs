use git2::Oid;

use super::{GraphSource, layout};
use crate::graph_layout::{GraphCommit, GraphResult};

pub(super) fn every_row(source: &GraphSource) -> GraphResult {
    layout(source, 0, usize::MAX)
}

pub(super) fn commits(graph: &GraphResult) -> Vec<Oid> {
    graph.commits.iter().map(|row| row.oid.oid()).collect()
}

pub(super) fn pills(row: &GraphCommit) -> Vec<&str> {
    row.refs
        .iter()
        .map(|label| label.short_name.as_str())
        .collect()
}

pub(super) fn lane_name(row: &GraphCommit) -> Option<&str> {
    row.lane_ref.as_ref().map(|label| label.short_name.as_str())
}

pub(super) fn lane_names(graph: &GraphResult) -> Vec<Option<&str>> {
    graph.commits.iter().map(lane_name).collect()
}
