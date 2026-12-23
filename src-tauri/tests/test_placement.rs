mod common;

use git2::Oid;
use trunk_git::oid_map::OidSet;
use trunk_git::placement::{Layout, assign_lanes};

use common::walk::{Walk, commit_ids};

/// The column and the colour a commit is drawn in.
fn lane_of(layout: &Layout, commit: Oid) -> (usize, usize) {
    let placement = &layout.placements[&commit];

    (placement.column, placement.color_index)
}

/// The commit that claimed the lane a commit sits in.
fn lane_claim_of(layout: &Layout, commit: Oid) -> Option<Oid> {
    layout.placements[&commit].lane_claim
}

/// One commit's whole edge list, in emission order, as `Kind(from->to)`. `EdgeType` has no
/// `PartialEq`, and asserting the list whole is what stops a second indistinguishable edge
/// from hiding a changed one.
fn edge_kinds(layout: &Layout, commit: Oid) -> Vec<String> {
    layout.placements[&commit]
        .edges
        .iter()
        .map(|e| format!("{:?}({}->{})", e.edge_type, e.from_column, e.to_column))
        .collect()
}

#[test]
fn a_linear_history_stacks_in_the_head_lane() {
    let history @ [tip, ..] = commit_ids::<3>();
    let walk = Walk::default().line(history).head(tip);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(history.map(|commit| lane_of(&layout, commit)), [(0, 0); 3]);
}

#[test]
fn the_head_chain_keeps_the_commit_whose_parents_are_unknown() {
    let [tip, boundary] = commit_ids();
    let walk = Walk::default().row(tip, [boundary]).head(tip);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(layout.head_chain, OidSet::from_iter([tip, boundary]));
}

#[test]
fn the_head_chain_keeps_the_root_commit() {
    let [tip, root] = commit_ids();
    let walk = Walk::default().line([tip, root]).head(tip);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(layout.head_chain, OidSet::from_iter([tip, root]));
}

#[test]
fn an_upstream_on_the_head_line_holds_the_lane_in_the_head_colour() {
    let [above, tip] = commit_ids();
    let walk = Walk::default().line([above, tip]).head(tip).upstream(above);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_of(&layout, above), (0, 0));
}

#[test]
fn an_upstream_that_never_reaches_head_yields_the_lane_a_fresh_colour() {
    let [above, tip, stranger, unknown] = commit_ids();
    let walk = Walk::default()
        .line([above, tip])
        .head(tip)
        .upstream(stranger)
        .unlisted(stranger, [unknown]);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_of(&layout, above), (0, 1));
}

#[test]
fn a_stash_never_extends_the_head_lane() {
    let [stash, tip] = commit_ids();
    let walk = Walk::default().stash(stash, [tip]).line([tip]).head(tip);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_of(&layout, stash), (0, 0));
}

/// A detached HEAD can sit on a commit the walk never lists as a row, a stash's index commit
/// among them, while a branch continues it.
#[test]
fn a_commit_continuing_a_head_tip_that_is_no_row_extends_the_head_lane() {
    let [above, tip] = commit_ids();
    let walk = Walk::default()
        .row(above, [tip])
        .unlisted(tip, [])
        .head(tip);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_of(&layout, above), (0, 1));
}

#[test]
fn a_stash_on_the_tracked_upstream_path_blocks_the_head_lane_extension() {
    let [above, stash, tip] = commit_ids();
    let walk = Walk::default()
        .row(above, [stash])
        .stash(stash, [tip])
        .line([tip])
        .head(tip)
        .upstream(above);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_of(&layout, above), (1, 1));
}

#[test]
fn a_merge_secondary_parent_never_takes_the_head_lane() {
    let [
        above_merge,
        other_tip,
        merge,
        first_parent,
        second_parent,
        other_mid,
        head,
        root,
    ] = commit_ids();
    let walk = Walk::default()
        .row(above_merge, [merge])
        .row(other_tip, [other_mid])
        .row(merge, [first_parent, second_parent])
        .row(first_parent, [root])
        .row(second_parent, [root])
        .row(other_mid, [root])
        .line([head, root])
        .head(head);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(
        (layout.placements[&second_parent].column, layout.max_columns),
        (3, 4)
    );
    assert_eq!(
        edge_kinds(&layout, merge),
        ["Straight(2->2)", "Straight(1->1)", "MergeRight(1->3)"]
    );
}

#[test]
fn a_parent_below_a_still_open_higher_lane_is_not_a_branch_tip() {
    let [
        near_tip,
        far_tip,
        near_mid,
        far_mid,
        near_base,
        far_base,
        head,
        root,
    ] = commit_ids();
    let walk = Walk::default()
        .row(near_tip, [near_mid])
        .row(far_tip, [far_mid])
        .row(near_mid, [near_base])
        .row(far_mid, [far_base])
        .row(near_base, [root])
        .row(far_base, [root])
        .line([head, root])
        .head(head);

    let layout = assign_lanes(&walk.placement());

    let placement = &layout.placements[&far_mid];
    assert_eq!(
        (
            placement.column,
            placement.is_branch_tip,
            layout.max_columns
        ),
        (2, false, 3)
    );
}

#[test]
fn an_inline_stash_keeps_a_live_lanes_pass_through_rail() {
    let [topic_tip, stash, head, topic_base, root] = commit_ids();
    let walk = Walk::default()
        .row(topic_tip, [topic_base])
        .stash(stash, [head])
        .row(head, [root])
        .line([topic_base, root])
        .head(head);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(
        edge_kinds(&layout, stash),
        ["Straight(1->1)", "Straight(0->0)"]
    );
}

#[test]
fn a_stash_below_the_head_tip_branches_out_of_the_head_lane() {
    let [stash, tip, mid, root] = commit_ids();
    let walk = Walk::default()
        .stash(stash, [mid])
        .line([tip, mid, root])
        .head(tip);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(layout.placements[&stash].column, 1);
}

#[test]
fn a_stash_on_the_upstream_extension_tip_inlines_into_the_head_lane() {
    let [stash, upstream, unpulled, head, root] = commit_ids();
    let walk = Walk::default()
        .stash(stash, [upstream])
        .line([upstream, unpulled, head, root])
        .head(head)
        .upstream(upstream);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_of(&layout, stash), (0, 0));
    assert_eq!(layout.max_columns, 1);
    assert_eq!(edge_kinds(&layout, upstream), ["Straight(0->0)"]);
}

#[test]
fn a_stash_on_the_tiebreak_extension_tip_inlines_into_the_head_lane() {
    let [stash, above, below, head, root] = commit_ids();
    let walk = Walk::default()
        .stash(stash, [above])
        .line([above, below, head, root])
        .head(head);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_of(&layout, stash), (0, 1));
    assert_eq!(layout.max_columns, 1);
}

#[test]
fn a_stash_inside_the_head_lane_extension_branches_right() {
    let [stash, upstream, unpulled, head, root] = commit_ids();
    let walk = Walk::default()
        .stash(stash, [unpulled])
        .line([upstream, unpulled, head, root])
        .head(head)
        .upstream(upstream);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(layout.placements[&stash].column, 1);
}

#[test]
fn a_merge_edge_back_to_the_merges_own_column_stays_straight() {
    let [merge, first, second] = commit_ids();
    let walk = Walk::default()
        .row(merge, [first, second])
        .line([first, second])
        .head(merge);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(
        edge_kinds(&layout, merge),
        ["Straight(0->0)", "Straight(0->0)"]
    );
}

#[test]
#[should_panic(expected = "placement: no parent list for")]
fn a_walk_member_the_parent_map_does_not_describe_is_fatal() {
    let [tip] = commit_ids();
    let mut input = Walk::default().line([tip]).head(tip).placement();
    input.parents.clear();

    let _ = assign_lanes(&input);
}

#[test]
#[should_panic(expected = "placement: cycle in parent map at")]
fn a_cycle_below_the_head_tip_is_fatal() {
    let [tip, ancestor] = commit_ids();
    let walk = Walk::default()
        .row(tip, [ancestor])
        .row(ancestor, [tip])
        .head(tip);

    let _ = assign_lanes(&walk.placement());
}

#[test]
#[should_panic(expected = "placement: cycle in parent map at")]
fn a_cycle_above_the_tracked_upstream_is_fatal() {
    let [tip, upstream, ancestor] = commit_ids();
    let walk = Walk::default()
        .line([tip])
        .unlisted(upstream, [ancestor])
        .unlisted(ancestor, [upstream])
        .head(tip)
        .upstream(upstream);

    let _ = assign_lanes(&walk.placement());
}

#[test]
fn a_commit_names_the_tip_that_claimed_its_lane() {
    let history @ [tip, ..] = commit_ids::<3>();
    let walk = Walk::default().line(history).head(tip);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(
        history.map(|commit| lane_claim_of(&layout, commit)),
        [Some(tip); 3]
    );
}

/// Naming a row by the nearest ref up its column would name `branch_a`, which does not
/// contain `branch_b`.
#[test]
fn a_reused_column_names_the_tip_that_claimed_it_this_time() {
    let [main3, branch_b, main2, merge, branch_a, main1, root] = commit_ids();
    let walk = Walk::default()
        .row(main3, [main2])
        .row(branch_b, [main2])
        .row(main2, [merge])
        .row(merge, [main1, branch_a])
        .row(branch_a, [root])
        .line([main1, root])
        .head(main3);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(
        lane_of(&layout, branch_a).0,
        lane_of(&layout, branch_b).0,
        "the shape under test is a reused column"
    );
    assert_eq!(lane_claim_of(&layout, branch_a), Some(branch_a));
    assert_eq!(lane_claim_of(&layout, branch_b), Some(branch_b));
}

#[test]
fn a_merged_branch_keeps_naming_itself_below_the_merge() {
    let [merge, side, base, root] = commit_ids();
    let walk = Walk::default()
        .row(merge, [base, side])
        .row(side, [root])
        .line([base, root])
        .head(merge);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_claim_of(&layout, side), Some(side));
    assert_eq!(lane_claim_of(&layout, merge), Some(merge));
}

/// The clean-worktree extension claims column 0 for `above` before the walk reaches `tip`,
/// which carries its own ref and takes the claim back.
#[test]
fn a_head_tip_behind_its_upstream_names_itself_not_the_upstream() {
    let [above, tip, root] = commit_ids();
    let walk = Walk::default()
        .line([above, tip, root])
        .head(tip)
        .upstream(above);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(lane_claim_of(&layout, above), Some(above));
    assert_eq!(lane_claim_of(&layout, tip), Some(tip));
}

/// A stash names a state, not a line of history, so the lane it tops still belongs to the
/// branch continuing below it.
#[test]
fn a_stash_never_claims_the_lane_it_inlines_into() {
    let [stash, tip, root] = commit_ids();
    let walk = Walk::default()
        .stash(stash, [tip])
        .line([tip, root])
        .head(tip);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(
        lane_of(&layout, stash).0,
        lane_of(&layout, tip).0,
        "the shape under test is an inlined stash"
    );
    assert_eq!(lane_claim_of(&layout, tip), Some(tip));
    assert_eq!(lane_claim_of(&layout, root), Some(tip));
}

/// The merge-13-freed-column-left fixture has this shape.
#[test]
fn a_tip_taking_a_freed_column_claims_it_from_the_previous_holder() {
    let [head, orphan, delta, root] = commit_ids();
    let walk = Walk::default()
        .row(head, [root])
        .row(orphan, [])
        .line([delta, root])
        .head(head);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(
        lane_of(&layout, orphan).0,
        lane_of(&layout, delta).0,
        "the shape under test reuses a freed column"
    );
    assert_ne!(
        lane_of(&layout, orphan).1,
        lane_of(&layout, delta).1,
        "the new lane takes a colour of its own"
    );
    assert_eq!(lane_claim_of(&layout, delta), Some(delta));
}

/// The stash opens the freed column without a claim, so the commit below it would inherit
/// `orphan`'s if that one were left behind.
#[test]
fn a_stash_taking_a_freed_column_clears_the_previous_holders_claim() {
    let [head, orphan, stash, below_stash, root] = commit_ids();
    let walk = Walk::default()
        .row(head, [root])
        .row(orphan, [])
        .stash(stash, [below_stash])
        .line([below_stash, root])
        .head(head);

    let layout = assign_lanes(&walk.placement());

    assert_eq!(
        lane_of(&layout, orphan).0,
        lane_of(&layout, stash).0,
        "the shape under test reuses a freed column"
    );
    assert_eq!(lane_claim_of(&layout, below_stash), Some(below_stash));
}
