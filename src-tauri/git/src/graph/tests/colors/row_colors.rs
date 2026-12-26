use crate::graph_layout::GraphCommit;

pub(super) fn colors(commits: &[GraphCommit]) -> Vec<(&str, usize, Vec<usize>)> {
    commits
        .iter()
        .map(|c| {
            let edges = c.edges.iter().map(|e| e.color_index).collect();

            (c.summary.as_str(), c.color_index, edges)
        })
        .collect()
}
