use git2::Repository;

use super::super::snapshot;
use crate::graph_input::RefVisibility;
use crate::graph_layout::{EdgeType, GraphCommit, GraphResult};

pub(super) fn laid_out(repo: &Repository) -> GraphResult {
    snapshot(repo, &RefVisibility::default()).unwrap().layout()
}

pub(super) fn row<'a>(commits: &'a [GraphCommit], summary: &str) -> &'a GraphCommit {
    commits
        .iter()
        .find(|c| c.summary == summary)
        .unwrap_or_else(|| panic!("no row {summary} in {:?}", summaries(commits)))
}

pub(super) fn row_of(commits: &[GraphCommit], summary: &str) -> usize {
    commits
        .iter()
        .position(|c| c.summary == summary)
        .unwrap_or_else(|| panic!("{summary} not found in {:?}", summaries(commits)))
}

pub(super) fn summaries(commits: &[GraphCommit]) -> Vec<&str> {
    commits.iter().map(|c| c.summary.as_str()).collect()
}

pub(super) fn columns<const N: usize>(commits: &[GraphCommit], rows: [&str; N]) -> [usize; N] {
    rows.map(|summary| row(commits, summary).column)
}

pub(super) fn stash_row(commits: &[GraphCommit]) -> &GraphCommit {
    commits.iter().find(|c| c.is_stash).expect("no stash row")
}

pub(super) fn stash_and_parent(commits: &[GraphCommit]) -> (usize, usize) {
    let stash_index = commits
        .iter()
        .position(|c| c.is_stash)
        .expect("no stash commit found");
    let parent_oid = &commits[stash_index].parent_oids[0];
    let parent_index = commits
        .iter()
        .position(|c| &c.oid == parent_oid)
        .expect("stash parent not found");

    (stash_index, parent_index)
}

pub(super) fn has_fork_right(commit: &GraphCommit) -> bool {
    commit
        .edges
        .iter()
        .any(|edge| matches!(edge.edge_type, EdgeType::ForkRight))
}
