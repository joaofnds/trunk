use super::rows::row;
use super::rule_inputs;
use crate::graph_layout::{EdgeType, GraphCommit};

#[test]
fn linear_topology() {
    let commits = rule_inputs::commits("linear-topology");

    let straight = (EdgeType::Straight, 0, 0);
    let rows: Vec<_> = commits.iter().map(|c| (c.column, edges_of(c))).collect();
    assert_eq!(
        rows,
        [
            (0, vec![straight.clone()]),
            (0, vec![straight]),
            (0, vec![])
        ]
    );
}

fn edges_of(commit: &GraphCommit) -> Vec<(EdgeType, usize, usize)> {
    commit
        .edges
        .iter()
        .map(|e| (e.edge_type.clone(), e.from_column, e.to_column))
        .collect()
}

#[test]
fn merge_commit_edges() {
    let commits = rule_inputs::commits("merge-feature");

    let merge = commits
        .iter()
        .find(|c| c.is_merge)
        .expect("no merge commit found");
    let has_merge_edge = merge
        .edges
        .iter()
        .any(|e| matches!(e.edge_type, EdgeType::MergeLeft | EdgeType::MergeRight));
    assert!(
        has_merge_edge,
        "merge commit has no MergeLeft/MergeRight edge"
    );
}

#[test]
fn is_merge_flag() {
    let commits = rule_inputs::commits("merge-feature");

    let merge_count = commits.iter().filter(|c| c.is_merge).count();
    let non_merge_count = commits.iter().filter(|c| !c.is_merge).count();
    assert_eq!(merge_count, 1, "expected exactly 1 merge commit");
    assert_eq!(non_merge_count, 2, "expected 2 non-merge commits");
}

#[test]
fn merge_has_first_parent_straight() {
    let commits = rule_inputs::commits("merge-feature");

    let merge = commits
        .iter()
        .find(|c| c.is_merge)
        .expect("no merge commit");
    let has_straight = merge
        .edges
        .iter()
        .any(|e| matches!(e.edge_type, EdgeType::Straight) && e.from_column == merge.column);
    assert!(
        has_straight,
        "merge commit missing first-parent Straight edge"
    );
}

#[test]
fn no_ghost_lanes_after_merge() {
    let commits = rule_inputs::commits("merge-two-parents");

    let feature_col = row(&commits, "F1").column;
    let c0 = row(&commits, "C0");
    let ghost_c0 = c0.edges.iter().any(|e| {
        e.from_column == feature_col
            && e.to_column == feature_col
            && matches!(e.edge_type, EdgeType::Straight)
    });
    assert!(
        !ghost_c0,
        "ghost lane detected at column {} on commit C0, edges: {:?}",
        feature_col, c0.edges
    );
    assert!(
        feature_col > 0,
        "feature branch F1 should be at column > 0, got {feature_col}"
    );
}

#[test]
fn no_ghost_lanes_criss_cross() {
    let commits = rule_inputs::commits("criss-cross-merge");

    let b1_col = row(&commits, "B1").column;
    let root_found = row(&commits, "Root");
    let ghost = root_found.edges.iter().any(|e| {
        e.from_column == b1_col
            && e.to_column == b1_col
            && matches!(e.edge_type, EdgeType::Straight)
    });
    assert!(
        !ghost,
        "ghost lane detected at column {} on Root, edges: {:?}",
        b1_col, root_found.edges
    );
}

#[test]
fn octopus_merge_compact() {
    let result = rule_inputs::walk("octopus-three-branches", 0, usize::MAX);

    assert!(
        result.max_columns <= 5,
        "octopus merge max_columns {} exceeds 5",
        result.max_columns
    );
}

#[test]
fn octopus_no_column_zero_theft() {
    let commits = rule_inputs::commits("octopus-two-branches");

    let octopus = row(&commits, "Octopus");
    let stealing: Vec<&str> = commits
        .iter()
        .filter(|c| octopus.parent_oids[1..].contains(&c.oid) && c.column == 0)
        .map(|c| c.summary.as_str())
        .collect();
    assert_eq!(stealing, Vec::<&str>::new());
}

#[test]
fn consistent_max_columns() {
    let result = rule_inputs::walk("merge-feature", 0, usize::MAX);

    let rightmost = result.commits.iter().map(|c| c.column).max().unwrap();
    assert!(
        rightmost < result.max_columns,
        "column {rightmost} with max_columns {}",
        result.max_columns
    );
}

#[test]
fn branch_fork_topology() {
    let commits = rule_inputs::commits("branch-fork");

    let c2 = row(&commits, "C2");
    let c1f = row(&commits, "C1");
    let c0f = row(&commits, "C0");
    let b0 = row(&commits, "B0");

    assert_eq!(c2.column, 0, "C2 (HEAD) should be at column 0");
    assert_eq!(c1f.column, 0, "C1 should be at column 0");
    assert_eq!(c0f.column, 0, "C0 should be at column 0");
    assert!(
        b0.column > 0,
        "B0 (topic branch) should be at column > 0, got {}",
        b0.column
    );

    let b0_has_straight = b0.edges.iter().any(|e| {
        matches!(e.edge_type, EdgeType::Straight)
            && e.from_column == b0.column
            && e.to_column == b0.column
    });
    assert!(
        b0_has_straight,
        "B0 should have Straight edge at its own column, edges: {:?}",
        b0.edges
    );

    let b0_has_fork = b0
        .edges
        .iter()
        .any(|e| matches!(e.edge_type, EdgeType::ForkLeft | EdgeType::ForkRight));
    assert!(
        !b0_has_fork,
        "B0 should not have fork edges, edges: {:?}",
        b0.edges
    );

    let c1_has_fork_out = c1f.edges.iter().any(|e| {
        matches!(e.edge_type, EdgeType::ForkRight)
            && e.from_column == c1f.column
            && e.to_column == b0.column
    });
    assert!(
        c1_has_fork_out,
        "C1 should have ForkRight edge toward B0's column {}, edges: {:?}",
        b0.column, c1f.edges
    );
}

#[test]
fn freed_column_reuse() {
    let commits = rule_inputs::commits("freed-column-reuse");

    let branch_a = row(&commits, "BranchA");
    let branch_b = row(&commits, "BranchB");

    assert!(branch_a.column > 0, "BranchA should be at column > 0");
    assert!(branch_b.column > 0, "BranchB should be at column > 0");
    assert_eq!(
        branch_a.column, branch_b.column,
        "BranchB (col {}) should reuse BranchA's freed column (col {})",
        branch_b.column, branch_a.column
    );
}
