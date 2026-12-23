mod common;

use std::collections::BTreeMap;

use trunk_git::graph_input::{
    CapturedGraph, CommitFacts, GraphSnapshot, GraphSource, RefVisibility, apply_visibility, layout,
};
use trunk_git::layout_dump;
use trunk_git::types::GraphResult;

use common::rows::{self, every_row};
use common::walk::{self, CAPTURED_COLOR, Walk, commit_ids, hiding};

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
    assert_eq!(row.oid, tip.to_string());
    assert_eq!(row.summary, "Add lib");
    assert_eq!(row.body.as_deref(), Some("why it changed"));
    assert_eq!(row.author_name, "Ada");
    assert_eq!(row.author_email, "ada@x.com");
    assert_eq!(row.author_timestamp, 2000);
    assert_eq!(rows::pills(row), ["main"]);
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
    assert_eq!(rows::pills(row), [""; 0]);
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

    assert_eq!(result.commits[0].parent_oids, [tip.to_string()]);
    assert!(!result.commits[0].is_merge);
    assert!(result.commits[0].is_stash);
}

#[test]
fn a_page_renders_only_the_requested_rows() {
    let [tip, mid, root] = commit_ids();
    let source = Walk::default().line([tip, mid, root]).head(tip).source();

    let result = layout(&source, 1, 1);

    assert_eq!(rows::commits(&result), [mid]);
}

/// A source exercising every field the committed form carries: two stashes whose order is
/// not the walk's, refs, a tracked upstream, a dirty worktree and a commit with a body.
fn source_using_every_captured_field() -> GraphSource {
    let [newer_stash, older_stash, tip, root, index] = commit_ids();
    let facts = CommitFacts {
        body: Some("why it changed".to_owned()),
        ..walk::facts(tip)
    };

    Walk::default()
        .stash(newer_stash, [tip, index])
        .stash(older_stash, [root])
        .line([tip, root])
        .checked_out(tip, "main")
        .upstream(root)
        .dirty_worktree()
        .reading(tip, facts)
        .source()
}

#[test]
fn the_committed_form_round_trips_a_source() {
    let source = source_using_every_captured_field();

    let restored = CapturedGraph::from_source(&source).to_source();

    let rendered =
        |source: &GraphSource| serde_json::to_string(&every_row(source)).expect("serialize layout");
    assert_eq!(rendered(&restored), rendered(&source));
}

#[test]
fn the_committed_form_keeps_the_stash_order_it_was_given() {
    let source = source_using_every_captured_field();

    let captured = CapturedGraph::from_source(&source);

    let [newer_stash, older_stash] = commit_ids();
    assert_eq!(
        captured.stashes,
        [newer_stash.to_string(), older_stash.to_string()]
    );
}

#[test]
#[should_panic(expected = "graph_input: malformed oid")]
fn a_truncated_oid_in_a_committed_input_is_fatal() {
    let captured = CapturedGraph {
        oids: vec!["abc".to_owned()],
        parents: BTreeMap::new(),
        stashes: Vec::new(),
        head_tip: None,
        tracked_upstream: None,
        worktree_dirty: false,
        commits: BTreeMap::new(),
        refs: BTreeMap::new(),
    };

    captured.to_source();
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

    assert_eq!(rows::lane_names(&result), [Some("main"); 3]);
}

/// A lane a tag cuts in two would read as two different branches.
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

    assert_eq!(rows::lane_names(&result), [Some("main"); 3]);
}

/// Deleting a branch whose tip is tagged leaves the tag as all that keeps its commits on the
/// graph.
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

    assert_eq!(rows::lane_name(&result.commits[1]), Some("v1.0.0"));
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

    assert_eq!(rows::lane_names(&page_without_the_tip), [Some("main"); 2]);
}

/// The ghost pill is drawn from `lane_ref` on the line it names.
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

/// João ruled out falling back to a branch that contains the commit, so the lane goes unnamed.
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

    assert_eq!(rows::lane_name(&result.commits[1]), None);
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

    assert_eq!(rows::lane_name(&result.commits[0]), Some("main"));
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

    assert_eq!(rows::lane_name(&result.commits[0]), Some("topic"));
}

/// The graph as it reads with `visibility` applied to `source`.
fn laid_out_under(visibility: &RefVisibility, source: &GraphSource) -> GraphResult {
    every_row(&apply_visibility(source, visibility))
}

/// `main` and `origin/topic`, one commit each off a shared root.
fn main_beside_a_remote_topic() -> GraphSource {
    let [topic, tip, root] = commit_ids();

    Walk::default()
        .row(topic, [root])
        .line([tip, root])
        .checked_out(tip, "main")
        .remote_branch(topic, "origin/topic")
        .source()
}

#[test]
fn a_hidden_ref_drops_its_pill_and_the_commits_only_it_reaches() {
    let [_topic, tip, root] = commit_ids();

    let result = laid_out_under(
        &hiding(["refs/remotes/origin/topic"]),
        &main_beside_a_remote_topic(),
    );

    assert_eq!(rows::commits(&result), [tip, root]);
    assert_eq!(rows::pills(&result.commits[0]), ["main"]);
}

#[test]
fn a_hidden_ref_leaves_every_other_row_in_its_column() {
    let source = main_beside_a_remote_topic();

    let result = laid_out_under(&hiding(["refs/remotes/origin/topic"]), &source);

    let columns = |graph: &GraphResult| -> Vec<usize> {
        graph.commits.iter().map(|row| row.column).collect()
    };
    assert_eq!(columns(&result), columns(&every_row(&source))[1..]);
}

/// Two rows, with `main` and `origin/main` both on the tip.
fn tip_with_local_and_remote_main() -> GraphSource {
    let [tip, root] = commit_ids();

    Walk::default()
        .line([tip, root])
        .branch(tip, "main")
        .remote_branch(tip, "origin/main")
        .source()
}

#[test]
fn a_snapshot_re_laid_out_under_a_visibility_equals_a_fresh_layout_under_it() {
    let source = tip_with_local_and_remote_main();
    let hidden = hiding(["refs/heads/main"]);

    let toggled = GraphSnapshot::new(source.clone(), RefVisibility::default())
        .with_visibility(hidden.clone());

    assert_eq!(toggled.visibility(), &hidden);
    assert_eq!(
        layout_dump::render(&toggled.layout()),
        layout_dump::render(&laid_out_under(&hidden, &source))
    );
}

#[test]
fn a_commit_a_visible_ref_still_reaches_keeps_its_row_and_names_itself_by_that_ref() {
    let [tip, root] = commit_ids();

    let result = laid_out_under(
        &hiding(["refs/heads/main"]),
        &tip_with_local_and_remote_main(),
    );

    assert_eq!(rows::commits(&result), [tip, root]);
    assert_eq!(rows::pills(&result.commits[0]), ["origin/main"]);
    assert_eq!(rows::lane_name(&result.commits[0]), Some("origin/main"));
}

/// Column 0, the WIP row and the head-lane extension all assume HEAD's tip is in the walk.
#[test]
fn heads_own_branch_survives_hiding_the_whole_local_section() {
    let [tip, root] = commit_ids();
    let source = Walk::default()
        .line([tip, root])
        .checked_out(tip, "main")
        .branch(tip, "other")
        .source();

    let result = laid_out_under(&hiding(["refs/heads/main", "refs/heads/other"]), &source);

    assert_eq!(rows::commits(&result), [tip, root]);
    assert_eq!(rows::pills(&result.commits[0]), ["main"]);
}

#[test]
fn hiding_a_remote_takes_only_its_own_branches() {
    let [origin_topic, fork_topic, root] = commit_ids();
    let source = Walk::default()
        .row(origin_topic, [root])
        .row(fork_topic, [root])
        .line([root])
        .head(root)
        .remote_branch(origin_topic, "origin/topic")
        .remote_branch(fork_topic, "origin-fork/topic")
        .source();

    let result = laid_out_under(&hiding(["refs/remotes/origin/topic"]), &source);

    assert_eq!(rows::commits(&result), [fork_topic, root]);
}

#[test]
fn hiding_a_ref_leaves_the_stashes_in_the_walk() {
    let [stash, topic, tip] = commit_ids();
    let source = Walk::default()
        .stash(stash, [tip])
        .row(topic, [tip])
        .line([tip])
        .head(tip)
        .branch(topic, "topic")
        .source();

    let result = laid_out_under(&hiding(["refs/heads/topic"]), &source);

    assert_eq!(rows::commits(&result), [stash, tip]);
}

#[test]
fn a_hidden_stash_leaves_the_walk() {
    let [stash, tip] = commit_ids();
    let source = Walk::default()
        .stash(stash, [tip])
        .line([tip])
        .head(tip)
        .source();
    let hidden = RefVisibility {
        hidden_stashes: [stash.to_string()].into(),
        ..RefVisibility::default()
    };

    let result = laid_out_under(&hidden, &source);

    assert_eq!(rows::commits(&result), [tip]);
}

#[test]
fn an_empty_visibility_changes_nothing() {
    let source = source_using_every_captured_field();

    let result = laid_out_under(&RefVisibility::default(), &source);

    assert_eq!(
        layout_dump::render(&result),
        layout_dump::render(&every_row(&source))
    );
}

/// `src/lib/refs/ref-visibility.ts` sends these names, and one it sends that the filter does
/// not read hides nothing.
#[test]
fn the_wire_form_matches_the_frontends_field_names() {
    let visibility = RefVisibility {
        hidden_refs: ["refs/heads/topic".to_owned()].into(),
        hidden_stashes: ["abc".to_owned()].into(),
    };

    let json = serde_json::to_value(&visibility).expect("serialize");

    assert_eq!(
        json,
        serde_json::json!({ "hiddenRefs": ["refs/heads/topic"], "hiddenStashes": ["abc"] })
    );
    let back: RefVisibility = serde_json::from_value(json).expect("round trip");
    assert_eq!(back, visibility);
}

#[test]
fn a_partial_wire_form_fills_in_the_visible_default() {
    let json = serde_json::json!({ "hiddenRefs": ["refs/heads/topic"] });

    let parsed: RefVisibility = serde_json::from_value(json).expect("parse");

    assert_eq!(parsed, hiding(["refs/heads/topic"]));
}

/// HEAD's branch one commit behind its upstream, the shape whose layout depends on the
/// worktree: clean, the upstream extends the HEAD lane; dirty, it forks.
fn branch_behind_its_upstream() -> Walk {
    let [upstream, tip, root] = commit_ids();

    Walk::default()
        .line([upstream, tip, root])
        .head(tip)
        .upstream(upstream)
}

#[test]
fn a_cached_dirty_selection_matches_fresh_placement_and_changes_branch_colour() {
    let clean = GraphSnapshot::new(
        branch_behind_its_upstream().source(),
        RefVisibility::default(),
    );

    let dirty = clean.with_worktree_dirty(true);

    let fresh = every_row(&branch_behind_its_upstream().dirty_worktree().source());
    assert_eq!(
        layout_dump::render(&dirty.layout()),
        layout_dump::render(&fresh)
    );
    assert!(!dirty.same_capture_as(&clean));
    let upstream_lane = |graph: &GraphSnapshot| {
        let row = graph.page(0, 1).commits.remove(0);
        (row.column, row.color_index)
    };
    assert_eq!(upstream_lane(&clean), (0, 0));
    assert_eq!(upstream_lane(&dirty), (1, 1));
}

#[test]
fn a_cached_clean_selection_restores_the_original_placement() {
    let source = branch_behind_its_upstream().source();
    let snapshot = GraphSnapshot::new(source.clone(), RefVisibility::default());

    let restored = snapshot
        .with_worktree_dirty(true)
        .with_worktree_dirty(false);

    assert!(snapshot.same_capture_as(&restored));
    assert_eq!(
        layout_dump::render(&restored.layout()),
        layout_dump::render(&every_row(&source))
    );
}

#[test]
fn a_cached_page_past_the_maximum_offset_is_empty() {
    let snapshot = GraphSnapshot::new(tip_with_local_and_remote_main(), RefVisibility::default());

    let page = snapshot.page(usize::MAX, 200);

    assert_eq!(rows::commits(&page), []);
}

#[test]
fn selected_review_members_keep_graph_order_and_omit_unrequested_rows() {
    let [tip, root, absent] = commit_ids();
    let snapshot = GraphSnapshot::new(tip_with_local_and_remote_main(), RefVisibility::default());

    let selected = snapshot.select([root, tip, root, absent].into_iter());

    assert_eq!(rows::commits(&selected), [tip, root]);
}

#[test]
fn a_plan_laid_out_ahead_matches_a_fresh_capture_of_that_worktree_state() {
    let clean = GraphSnapshot::new(
        branch_behind_its_upstream().source(),
        RefVisibility::default(),
    );

    clean.lay_out_unobserved_worktree_state();

    let fresh = every_row(&branch_behind_its_upstream().dirty_worktree().source());
    assert_eq!(
        layout_dump::render(&clean.with_worktree_dirty(true).layout()),
        layout_dump::render(&fresh)
    );
}
