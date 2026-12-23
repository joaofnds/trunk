use super::rows::row;
use super::rule_inputs;
use crate::types::GraphCommit;

#[test]
fn color_index_deterministic() {
    let result1 = rule_inputs::walk("merge-feature", 0, usize::MAX);
    let result2 = rule_inputs::walk("merge-feature", 0, usize::MAX);

    assert_eq!(colors(&result1.commits), colors(&result2.commits));
}

/// Each row's colour and the colours of its edges.
fn colors(commits: &[GraphCommit]) -> Vec<(&str, usize, Vec<usize>)> {
    commits
        .iter()
        .map(|c| {
            let edges = c.edges.iter().map(|e| e.color_index).collect();

            (c.summary.as_str(), c.color_index, edges)
        })
        .collect()
}

#[test]
fn color_index_head_zero() {
    let commits = rule_inputs::commits("merge-feature");

    let head = commits.iter().find(|c| c.is_head).expect("no HEAD commit");
    assert_eq!(
        head.color_index, 0,
        "HEAD commit should have color_index 0, got {}",
        head.color_index
    );

    let recolored: Vec<&str> = commits
        .iter()
        .filter(|c| c.column == 0 && c.in_head_chain && c.color_index != 0)
        .map(|c| c.summary.as_str())
        .collect();
    assert_eq!(recolored, Vec::<&str>::new());
}

#[test]
fn ref_label_color_index() {
    let commits = rule_inputs::commits("merge-feature");

    let labels: Vec<(&str, usize)> = commits
        .iter()
        .flat_map(|c| &c.refs)
        .map(|r| (r.short_name.as_str(), r.color_index))
        .collect();
    let rows: Vec<(&str, usize)> = commits
        .iter()
        .flat_map(|c| {
            c.refs
                .iter()
                .map(|r| (r.short_name.as_str(), c.color_index))
        })
        .collect();
    assert_ne!(labels, []);
    assert_eq!(labels, rows);
}

#[test]
fn head_lane_carries_two_colors_above_a_non_upstream_continuation() {
    let commits = rule_inputs::commits("non-upstream-continuation");

    let lane_zero = commits.iter().filter(|c| c.column == 0).count();
    assert_eq!(lane_zero, 3, "all three rows share lane 0");
    assert_ne!(
        row(&commits, "later1").color_index,
        row(&commits, "base2").color_index,
        "lane 0 carries two colors: a non-upstream continuation does not inherit HEAD's"
    );
    assert_eq!(
        row(&commits, "base2").color_index,
        0,
        "HEAD's own chain keeps color 0"
    );
}
