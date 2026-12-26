use crate::markdown::tests::fixtures::{assert_lacks, changed};

#[track_caller]
pub(super) fn assert_washed(before: &str, after: &str) {
    let block = changed(before, after);

    assert_lacks(&block.before, "md-word");
    assert_lacks(&block.after, "md-word");
    assert!(!block.has_tints, "{block:?}");
}
