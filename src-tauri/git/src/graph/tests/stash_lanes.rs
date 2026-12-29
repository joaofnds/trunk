use super::rows::{columns, has_fork_right, row, stash_and_parent, stash_row};
use super::rule_inputs;
use crate::graph_layout::EdgeType;

#[test]
fn stash_inline_on_head_tip() {
    let commits = rule_inputs::commits("stash-on-head-tip");

    let stash = stash_row(&commits);
    let parent = row(&commits, "C2");
    assert_eq!(
        (stash.column, stash.color_index),
        (parent.column, parent.color_index)
    );
    assert_eq!(parent.column, 0);
}

#[test]
fn a_stash_is_a_branch_tip_with_one_parent() {
    let commits = rule_inputs::commits("stash-on-head-tip");

    let stash = stash_row(&commits);
    assert!(stash.is_branch_tip);
    assert!(!stash.is_merge);
    assert_eq!(stash.parent_oids.len(), 1);
}

#[test]
fn an_inline_stash_is_the_only_dashed_line_in_its_lane() {
    let commits = rule_inputs::commits("stash-on-head-tip");

    let lines: Vec<_> = commits
        .iter()
        .flat_map(|c| &c.edges)
        .map(|edge| {
            (
                edge.edge_type.clone(),
                edge.from_column,
                edge.to_column,
                edge.dashed,
            )
        })
        .collect();
    let straight = |dashed| (EdgeType::Straight, 0, 0, dashed);
    assert_eq!(
        lines,
        [
            straight(true),
            straight(false),
            straight(false),
            straight(false)
        ]
    );
}

#[test]
fn multiple_stashes_on_same_parent() {
    let commits = rule_inputs::commits("two-stashes-one-parent");

    let stashes: Vec<_> = commits.iter().filter(|c| c.is_stash).collect();
    assert_eq!(
        stashes.len(),
        2,
        "expected 2 stash commits, got {}",
        stashes.len()
    );

    let c1 = row(&commits, "C1");

    assert!(stashes.iter().all(|s| s.is_branch_tip));

    let inline_count = stashes.iter().filter(|s| s.column == c1.column).count();
    let branched_count = stashes.iter().filter(|s| s.column > c1.column).count();
    assert_eq!(
        inline_count,
        1,
        "exactly 1 stash should be inline at parent col {}, stash cols: {:?}",
        c1.column,
        stashes.iter().map(|s| s.column).collect::<Vec<_>>()
    );
    assert_eq!(
        branched_count,
        1,
        "exactly 1 stash should branch right, stash cols: {:?}",
        stashes.iter().map(|s| s.column).collect::<Vec<_>>()
    );

    let fork_count = c1
        .edges
        .iter()
        .filter(|edge| matches!(edge.edge_type, EdgeType::ForkRight))
        .count();
    assert_eq!(
        fork_count, 1,
        "C1 should have 1 ForkRight edge (branched stash only), edges: {:?}",
        c1.edges
    );

    let dashed_forks = c1
        .edges
        .iter()
        .filter(|edge| matches!(edge.edge_type, EdgeType::ForkRight) && edge.dashed)
        .count();
    assert_eq!(
        dashed_forks, 1,
        "ForkRight edge should be dashed, edges: {:?}",
        c1.edges
    );
}

#[test]
fn stash_branches_right_when_head_chain_occupies_lane() {
    let commits = rule_inputs::commits("stash-on-mid-chain");

    let c1 = row(&commits, "C1");
    let stash = commits
        .iter()
        .find(|c| c.is_stash)
        .expect("stash not found");

    assert!(
        stash.column > c1.column,
        "stash on mid-chain parent should branch right (col > {}), got col {}",
        c1.column,
        stash.column
    );

    let fork_count = c1
        .edges
        .iter()
        .filter(|edge| matches!(edge.edge_type, EdgeType::ForkRight))
        .count();
    assert_eq!(
        fork_count, 1,
        "C1 should have 1 ForkRight edge, edges: {:?}",
        c1.edges
    );
}

#[test]
fn stash_inline_with_topic_branch() {
    let commits = rule_inputs::commits("stash-with-topic-branch");

    let c1 = row(&commits, "C1");
    let stash = commits.iter().find(|c| c.is_stash).expect("no stash found");

    assert_eq!(
        stash.column, c1.column,
        "stash should be inline at parent's column {}, got col {}",
        c1.column, stash.column
    );

    let c1_fork = c1
        .edges
        .iter()
        .find(|edge| matches!(edge.edge_type, EdgeType::ForkRight));
    assert!(
        c1_fork.is_none(),
        "C1 should NOT have ForkRight for inline stash, edges: {:?}",
        c1.edges
    );
}

#[test]
fn stash_branches_right_when_worktree_dirty() {
    let commits = rule_inputs::commits("stash-tip-dirty-tracked");

    let (stash_index, parent_index) = stash_and_parent(&commits);
    let stash = &commits[stash_index];
    let parent = &commits[parent_index];
    assert_eq!(
        stash.column, 1,
        "dirty worktree should push the stash off the WIP column, got col {}",
        stash.column
    );
    assert_ne!(
        stash.color_index, 0,
        "branching stash should take its own color, edges: {:?}",
        stash.edges
    );
    let stash_straight = stash.edges.iter().find(|edge| {
        matches!(edge.edge_type, EdgeType::Straight) && edge.from_column == 1 && edge.to_column == 1
    });
    assert!(
        stash_straight.is_some_and(|edge| edge.dashed),
        "stash should have a dashed Straight at column 1, edges: {:?}",
        stash.edges
    );
    let parent_fork = parent.edges.iter().find(|edge| {
        matches!(edge.edge_type, EdgeType::ForkRight)
            && edge.from_column == 0
            && edge.to_column == 1
    });
    assert!(
        parent_fork.is_some_and(|edge| edge.dashed),
        "stash parent should emit a dashed ForkRight 0->1, edges: {:?}",
        parent.edges
    );
}

#[test]
fn stash_branches_right_when_only_untracked() {
    let commits = rule_inputs::commits("stash-tip-untracked");

    let (stash_index, _) = stash_and_parent(&commits);
    assert_eq!(
        commits[stash_index].column, 1,
        "an untracked file alone is dirty; status options must include untracked"
    );
}

#[test]
fn stash_branches_right_when_only_staged() {
    let commits = rule_inputs::commits("stash-tip-staged");

    let (stash_index, _) = stash_and_parent(&commits);
    assert_eq!(
        commits[stash_index].column, 1,
        "a staged-only change is dirty; the mask must include the INDEX_* bits"
    );
}

#[test]
fn stash_stays_inline_when_worktree_clean() {
    let commits = rule_inputs::commits("stash-tip-clean");

    let (stash_index, parent_index) = stash_and_parent(&commits);
    let stash = &commits[stash_index];
    let parent = &commits[parent_index];
    assert_eq!(
        stash.column, 0,
        "clean worktree should keep the stash inline"
    );
    assert_eq!(
        stash.color_index, 0,
        "inline stash should inherit the HEAD lane's color"
    );
    assert!(
        !parent
            .edges
            .iter()
            .any(|edge| matches!(edge.edge_type, EdgeType::ForkRight)),
        "inline stash's parent should emit no ForkRight, edges: {:?}",
        parent.edges
    );
}

#[test]
fn stash_branches_right_when_the_head_lane_extends() {
    let commits = rule_inputs::commits("stash-under-extended-head-lane");

    let stash = commits.iter().find(|c| c.is_stash).expect("no stash row");
    assert_ne!(
        stash.column, 0,
        "the unpulled chain owns lane 0, so the stash branches right"
    );
    assert_eq!(columns(&commits, ["up5", "up4", "up3"]), [0; 3]);
}

#[test]
fn a_stash_on_the_upstream_extension_tip_inlines_end_to_end() {
    let commits = rule_inputs::commits("stash-on-upstream-extension-tip");

    let stash = commits.iter().find(|c| c.is_stash).expect("no stash row");
    assert_eq!(
        (stash.column, stash.color_index),
        (0, 0),
        "the stash joins the lane its parent, the extension tip, already holds"
    );
    assert!(
        !has_fork_right(row(&commits, "up5")),
        "nothing branches out of the extension tip"
    );
}
