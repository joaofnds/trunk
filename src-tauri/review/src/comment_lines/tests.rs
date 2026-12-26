use serde::Deserialize as _;
use serde::de::value::{Error, MapDeserializer};

use crate::comment_lines::CommentLines;
use crate::test_review::run_of;

fn sent(lines: [u32; 2]) -> Result<CommentLines, Error> {
    let named = ["start_line", "end_line"].into_iter().zip(lines);

    CommentLines::deserialize(MapDeserializer::new(named))
}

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
