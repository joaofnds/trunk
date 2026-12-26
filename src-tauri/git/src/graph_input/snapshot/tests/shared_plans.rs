use std::sync::Arc;

use crate::graph_input::snapshot::GraphSnapshot;

pub(super) fn assert_shares_its_plans(first: &GraphSnapshot, second: &GraphSnapshot) {
    assert!(Arc::ptr_eq(&first.capture, &second.capture));
    assert!(Arc::ptr_eq(&first.visible, &second.visible));
    assert!(Arc::ptr_eq(&first.layouts, &second.layouts));
    assert!(Arc::ptr_eq(&first.positions, &second.positions));
}
