use git2::Oid;
use trunk_git::graph_layout::{GraphCommit, GraphResult};
use trunk_git::test_rows::blank_row;

pub(super) fn drawn(oid: Oid) -> GraphCommit {
    blank_row(oid.into())
}

pub(super) fn graph(commits: Vec<GraphCommit>) -> GraphResult {
    GraphResult {
        commits,
        max_columns: 1,
    }
}
