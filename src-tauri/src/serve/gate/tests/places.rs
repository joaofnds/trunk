use std::sync::Arc;

use crate::serve::gate::{Gate, Place};

pub(super) fn admitted(gate: &Arc<Gate>) -> Place {
    gate.admit()
        .unwrap_or_else(|refused| panic!("the gate is {refused:?}"))
}

pub(super) fn ended(gate: &Gate) -> bool {
    gate.counts().ended()
}
