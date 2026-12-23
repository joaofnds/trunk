//! The word diff, regrouped into the runs the reader sees.

use super::units::Unit;
use std::ops::Range;

/// A stretch that is the same on both sides, or was rewritten.
pub(super) struct Run {
    pub(super) rewritten: bool,
    pub(super) before: Range<usize>,
    pub(super) after: Range<usize>,
}

/// The runs `before` and `after` differ by, in order.
///
/// The spaces between rewritten words survive an edit, so taking the diff one step
/// at a time would shatter one rewrite into single-word pairs. Matching whitespace
/// between two rewritten stretches joins them into one.
pub(super) fn runs(before: &[Unit], after: &[Unit]) -> Vec<Run> {
    let ops = similar::capture_diff_slices(similar::Algorithm::Myers, before, after);
    let is_equal = |op: &similar::DiffOp| matches!(op, similar::DiffOp::Equal { .. });
    let mut runs: Vec<Run> = Vec::new();

    for (at, op) in ops.iter().enumerate() {
        let (old, new) = (op.old_range(), op.new_range());
        let joins = !is_equal(op)
            || (ops.get(at + 1).is_some_and(|next| !is_equal(next))
                && after[new.clone()].iter().all(Unit::is_blank));

        match runs.last_mut() {
            Some(last) if last.rewritten && joins => {
                last.before.end = old.end;
                last.after.end = new.end;
            }
            _ => runs.push(Run {
                rewritten: !is_equal(op),
                before: old,
                after: new,
            }),
        }
    }

    runs
}
