use super::*;
use crate::graph_input::drawn_rows::{self, every_row};
use crate::graph_input::hand_walk::{CAPTURED_COLOR, Walk, commit_ids};

#[test]
fn a_page_row_carries_the_captured_facts_and_refs() {
    let [tip, root] = commit_ids();
    let facts = CommitFacts {
        summary: "Add lib".to_owned(),
        body: Some("why it changed".to_owned()),
        author_name: "Ada".to_owned(),
        author_email: "ada@x.com".to_owned(),
        author_timestamp: 2000,
    };
    let source = Walk::default()
        .line([tip, root])
        .checked_out(tip, "main")
        .reading(tip, facts)
        .source();

    let result = every_row(&source);

    let row = &result.commits[0];
    assert_eq!(row.oid, tip.into());
    assert_eq!(row.summary, "Add lib");
    assert_eq!(row.body.as_deref(), Some("why it changed"));
    assert_eq!(row.author_name, "Ada");
    assert_eq!(row.author_email, "ada@x.com");
    assert_eq!(row.author_timestamp, 2000);
    assert_eq!(drawn_rows::pills(row), ["main"]);
    assert_eq!(row.refs[0].color_index, 0);
    assert!(row.is_head);
}

#[test]
fn a_row_no_ref_points_at_carries_none() {
    let [tip, root] = commit_ids();
    let source = Walk::default()
        .line([tip, root])
        .checked_out(tip, "main")
        .source();

    let result = every_row(&source);

    let row = &result.commits[1];
    assert_eq!(drawn_rows::pills(row), [""; 0]);
    assert!(!row.is_head);
}

#[test]
fn a_stash_row_exposes_only_its_first_parent() {
    let [stash, tip, index, untracked] = commit_ids();
    let source = Walk::default()
        .stash(stash, [tip, index, untracked])
        .line([tip])
        .head(tip)
        .source();

    let result = every_row(&source);

    assert_eq!(result.commits[0].parent_oids, [tip.into()]);
    assert!(!result.commits[0].is_merge);
    assert!(result.commits[0].is_stash);
}

#[test]
fn a_page_renders_only_the_requested_rows() {
    let [tip, mid, root] = commit_ids();
    let source = Walk::default().line([tip, mid, root]).head(tip).source();

    let result = layout(&source, 1, 1);

    assert_eq!(drawn_rows::commits(&result), [mid]);
}

#[test]
fn every_row_of_a_lane_names_the_ref_that_claimed_it() {
    let [tip, mid, root] = commit_ids();
    let source = Walk::default()
        .line([tip, mid, root])
        .head(tip)
        .branch(tip, "main")
        .source();

    let result = every_row(&source);

    assert_eq!(drawn_rows::lane_names(&result), [Some("main"); 3]);
}

#[test]
fn a_tag_inside_a_branchs_lane_does_not_name_it() {
    let [tip, tagged, root] = commit_ids();
    let source = Walk::default()
        .line([tip, tagged, root])
        .head(tip)
        .branch(tip, "main")
        .tag(tagged, "v1.0.0")
        .source();

    let result = every_row(&source);

    assert_eq!(drawn_rows::lane_names(&result), [Some("main"); 3]);
}

#[test]
fn a_lane_only_a_tag_holds_is_named_by_that_tag() {
    let [head, tagged, root] = commit_ids();
    let source = Walk::default()
        .row(head, [root])
        .row(tagged, [root])
        .line([root])
        .head(head)
        .branch(head, "main")
        .tag(tagged, "v1.0.0")
        .source();

    let result = every_row(&source);

    assert_eq!(drawn_rows::lane_name(&result.commits[1]), Some("v1.0.0"));
}

#[test]
fn a_lane_whose_claiming_ref_is_beyond_the_page_still_names_it() {
    let [tip, mid, root] = commit_ids();
    let source = Walk::default()
        .line([tip, mid, root])
        .head(tip)
        .branch(tip, "main")
        .source();

    let page_without_the_tip = layout(&source, 1, 2);

    assert_eq!(
        drawn_rows::lane_names(&page_without_the_tip),
        [Some("main"); 2]
    );
}

#[test]
fn a_lane_ref_carries_the_lanes_own_colour() {
    let [topic, other, root] = commit_ids();
    let source = Walk::default()
        .row(topic, [root])
        .row(other, [root])
        .line([root])
        .head(root)
        .branch(topic, "topic")
        .source();

    let result = every_row(&source);

    let row = &result.commits[0];
    assert_eq!(
        row.lane_ref.as_ref().map(|label| label.color_index),
        Some(row.color_index)
    );
    assert_ne!(row.color_index, CAPTURED_COLOR);
}

#[test]
fn a_lane_that_only_a_detached_head_opens_goes_unnamed() {
    let [detached, main, root] = commit_ids();
    let source = Walk::default()
        .row(detached, [root])
        .row(main, [root])
        .line([root])
        .detached(detached)
        .branch(main, "main")
        .source();

    let result = every_row(&source);

    assert_eq!(drawn_rows::lane_names(&result), [None, Some("main"), None]);
}

#[test]
fn a_lane_claim_a_detached_head_shares_names_the_branch() {
    let [tip, root] = commit_ids();
    let source = Walk::default()
        .line([tip, root])
        .detached(tip)
        .branch(tip, "main")
        .source();

    let result = every_row(&source);

    assert_eq!(drawn_rows::lane_names(&result), [Some("main"); 2]);
}

/// The lane goes unnamed rather than falling back to a branch that contains the commit.
#[test]
fn a_merged_branch_with_no_ref_left_on_its_tip_draws_no_pill() {
    let [merge, side, base, root] = commit_ids();
    let source = Walk::default()
        .row(merge, [base, side])
        .row(side, [root])
        .line([base, root])
        .head(merge)
        .branch(merge, "main")
        .source();

    let result = every_row(&source);

    assert_eq!(drawn_rows::lane_name(&result.commits[1]), None);
}

/// The frontend's `sortRefs` ranks a commit's pills the same way, so the lane and the pill on
/// its tip name one ref.
#[test]
fn a_lane_claim_carrying_several_refs_names_the_local_branch_over_the_tag() {
    let [tip, root] = commit_ids();
    let source = Walk::default()
        .line([tip, root])
        .head(tip)
        .remote_branch(tip, "origin/main")
        .tag(tip, "v1.0.0")
        .branch(tip, "main")
        .source();

    let result = every_row(&source);

    assert_eq!(drawn_rows::lane_name(&result.commits[0]), Some("main"));
}

#[test]
fn a_lane_claim_two_branches_share_names_the_one_head_is_on() {
    let [tip, root] = commit_ids();
    let source = Walk::default()
        .line([tip, root])
        .branch(tip, "main")
        .checked_out(tip, "topic")
        .source();

    let result = every_row(&source);

    assert_eq!(drawn_rows::lane_name(&result.commits[0]), Some("topic"));
}
