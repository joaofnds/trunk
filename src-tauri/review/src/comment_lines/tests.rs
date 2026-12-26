mod sent_lines;

use crate::test_review::run_of;
use sent_lines::sent;

#[test]
fn a_comment_is_taken_on_a_run_of_lines() {
    assert_eq!(sent([2, 5]), Ok(run_of(2..=5).into()));
}

#[test]
fn a_comment_from_line_zero_is_refused() {
    assert!(sent([0, 1]).is_err());
}

#[test]
fn a_comment_ending_before_it_starts_is_refused() {
    assert!(sent([3, 2]).is_err());
}
