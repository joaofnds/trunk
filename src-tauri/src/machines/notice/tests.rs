use serde_json::json;

use super::*;
use crate::machines::Unreached;

#[test]
fn a_machine_a_change_must_mend_is_told_as_one() {
    let failure = Failure::needing_a_change(
        "Trunk's background service there stopped",
        Unreached::NotServing,
    );

    let Notice::Machine(told) = Notice::not_connected("delta", Some(&failure)) else {
        panic!("a machine not connected is told as a machine");
    };

    assert_eq!(
        serde_json::to_value(told).unwrap(),
        json!({ "machine": "delta", "connected": false, "reason": "Trunk's background service there stopped", "needs_a_change": true })
    );
}
