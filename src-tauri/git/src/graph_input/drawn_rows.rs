//! What a laid-out graph shows on its rows, in the order it draws them.

use super::{GraphSource, layout};
use crate::types::{GraphCommit, GraphResult};
use git2::Oid;

pub(super) fn every_row(source: &GraphSource) -> GraphResult {
    layout(source, 0, usize::MAX)
}

pub(super) fn commits(graph: &GraphResult) -> Vec<Oid> {
    graph
        .commits
        .iter()
        .map(|row| Oid::from_str(&row.oid).expect("a row carries its commit's id"))
        .collect()
}

pub(super) fn pills(row: &GraphCommit) -> Vec<&str> {
    row.refs
        .iter()
        .map(|label| label.short_name.as_str())
        .collect()
}

/// The ref naming the lane the row sits in.
pub(super) fn lane_name(row: &GraphCommit) -> Option<&str> {
    row.lane_ref.as_ref().map(|label| label.short_name.as_str())
}

pub(super) fn lane_names(graph: &GraphResult) -> Vec<Option<&str>> {
    graph.commits.iter().map(lane_name).collect()
}
