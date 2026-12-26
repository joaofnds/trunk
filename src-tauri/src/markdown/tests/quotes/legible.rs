use crate::markdown::tests::fixtures::diff_rows;
use crate::markdown::tests::legibility::illegible_rows;

#[track_caller]
pub(super) fn assert_legible(before: &str, after: &str) {
    assert_eq!(illegible_rows(&diff_rows(before, after)), []);
}
