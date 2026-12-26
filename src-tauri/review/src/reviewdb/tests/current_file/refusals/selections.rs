use crate::content_pin::Selection;
use crate::test_review::run_of;

pub(super) fn first_line() -> Selection {
    Selection::Lines(run_of(1..=1))
}
