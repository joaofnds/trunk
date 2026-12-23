use super::*;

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
