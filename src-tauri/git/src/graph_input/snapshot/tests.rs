use super::*;
use crate::graph_input::drawn_rows::{self, every_row};
use crate::graph_input::hand_walk::{Walk, commit_ids, hiding, tip_with_local_and_remote_main};
use crate::layout_dump;

#[test]
fn a_capture_lays_out_only_the_worktree_state_it_observed() {
    let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());

    assert!(clean.layouts[0].get().is_some());
    assert!(clean.layouts[1].get().is_none());
}

#[test]
fn laying_out_ahead_lays_out_the_worktree_state_not_observed() {
    let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());

    clean.lay_out_unobserved_worktree_state();

    assert!(clean.layouts[1].get().is_some());
}

#[test]
fn a_new_worktree_observation_lays_out_its_state_before_any_read() {
    let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());

    let dirty = clean.with_worktree_dirty(true);

    assert!(dirty.layouts[1].get().is_some());
}

#[test]
fn a_dirty_observation_shares_both_placement_plans() {
    let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());

    let dirty = clean.with_worktree_dirty(true);

    assert_shares_its_plans(&clean, &dirty);
}

#[test]
fn an_observation_that_turned_clean_again_shares_both_placement_plans() {
    let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());

    let restored = clean.with_worktree_dirty(true).with_worktree_dirty(false);

    assert_shares_its_plans(&clean, &restored);
}

fn assert_shares_its_plans(first: &GraphSnapshot, second: &GraphSnapshot) {
    assert!(Arc::ptr_eq(&first.capture, &second.capture));
    assert!(Arc::ptr_eq(&first.visible, &second.visible));
    assert!(Arc::ptr_eq(&first.layouts, &second.layouts));
    assert!(Arc::ptr_eq(&first.positions, &second.positions));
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
        layout_dump::render(&every_row(&apply_visibility(&source, &hidden)))
    );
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

    assert_eq!(drawn_rows::commits(&page), []);
}

#[test]
fn selected_review_members_keep_graph_order_and_omit_unrequested_rows() {
    let [tip, root, absent] = commit_ids();
    let snapshot = GraphSnapshot::new(tip_with_local_and_remote_main(), RefVisibility::default());

    let selected = snapshot.select([root, tip, root, absent].into_iter());

    assert_eq!(drawn_rows::commits(&selected), [tip, root]);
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
