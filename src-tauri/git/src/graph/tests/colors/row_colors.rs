use crate::graph_layout::GraphCommit;

pub(super) fn colors(commits: &[GraphCommit]) -> Vec<(&str, usize, Vec<usize>)> {
    commits
        .iter()
        .map(|commit| {
            let edges = commit.edges.iter().map(|edge| edge.color_index).collect();

            (commit.summary.as_str(), commit.color_index, edges)
        })
        .collect()
}
