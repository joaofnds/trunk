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
fn worktree_observations_share_both_placement_plans() {
    let clean = GraphSnapshot::new(GraphSource::default(), RefVisibility::default());
    let dirty = clean.with_worktree_dirty(true);
    let restored = dirty.with_worktree_dirty(false);

    for observation in [&dirty, &restored] {
        assert!(Arc::ptr_eq(&clean.capture, &observation.capture));
        assert!(Arc::ptr_eq(&clean.visible, &observation.visible));
        assert!(Arc::ptr_eq(&clean.layouts, &observation.layouts));
        assert!(Arc::ptr_eq(&clean.positions, &observation.positions));
    }
}
