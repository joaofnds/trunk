use super::followed;
use crate::file_history::press::LineSpan;
use trunk_git::error::Code;

const fn span(first: u32, last: u32) -> LineSpan {
    LineSpan { first, last }
}

fn refusal(span: LineSpan) -> Code {
    followed(span).unwrap_err().code
}

#[test]
fn follows_the_span_as_a_range() {
    assert_eq!(followed(span(3, 5)).unwrap(), 3..=5);
}

#[test]
fn follows_one_line() {
    assert_eq!(followed(span(1, 1)).unwrap(), 1..=1);
}

#[test]
fn refuses_a_span_from_line_zero() {
    assert_eq!(refusal(span(0, 2)), Code::InvalidRange);
}

#[test]
fn refuses_a_span_that_ends_before_it_starts() {
    assert_eq!(refusal(span(3, 2)), Code::InvalidRange);
}
