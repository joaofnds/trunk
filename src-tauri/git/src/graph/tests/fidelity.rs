//! Rebuild every repository a named-rule test was captured from, capture it through
//! the production path, and compare against the committed input.
//!
//! A named-rule test reads `graph-corpus/rule-inputs/<shape>.json` and never calls `capture()`, so
//! without this check the claim "the committed data is what the repository produces" would be
//! true only on the day it was captured. `just graph-fidelity` runs it alone.

mod captured_shapes;

use captured_shapes::input_drift;

const DRIFT_HINT: &str = "A captured input that no longer matches a fresh capture is a \
suspected defect, not a stale artifact. The tests reading it are pinned against data the \
repository no longer produces. Investigate first; re-capture with `just graph-capture` only \
once you know why it moved, and only at the user's explicit direction.";

#[test]
fn every_committed_input_matches_a_fresh_capture() {
    let drifted = input_drift();

    assert!(
        drifted.is_empty(),
        "{} captured input(s) no longer match a fresh capture:\n  {}\n\n{DRIFT_HINT}",
        drifted.len(),
        drifted.join("\n  "),
    );
}
