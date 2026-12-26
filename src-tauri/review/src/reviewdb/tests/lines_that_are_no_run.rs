use std::ops::RangeInclusive;

use crate::resolution::OrphanReason;
use crate::reviewdb::tests::fixtures::stored_lines::a_comment_stored_on;

const BACKWARDS: RangeInclusive<u32> = RangeInclusive::new(3, 2);
const FROM_ZERO: RangeInclusive<u32> = 0..=1;

#[test]
fn a_stored_comment_ending_before_it_starts_is_orphaned() {
    let repo = a_comment_stored_on(BACKWARDS);

    assert_eq!(repo.resolved_commits(), [Err(OrphanReason::LineOutOfRange)]);
}

#[test]
fn a_stored_comment_starting_at_zero_is_orphaned() {
    let repo = a_comment_stored_on(FROM_ZERO);

    assert_eq!(repo.resolved_commits(), [Err(OrphanReason::LineOutOfRange)]);
}

#[test]
fn a_review_holding_one_still_opens_with_the_lines_as_they_were_kept() {
    let repo = a_comment_stored_on(BACKWARDS);

    let document = repo.document(&repo.only_review().id);

    assert!(document.contains("a.txt:L3-L2"), "{document}");
}
