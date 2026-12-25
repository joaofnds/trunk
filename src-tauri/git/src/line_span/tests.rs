use super::*;

fn refusal_of(lines: RangeInclusive<u32>) -> Code {
    LineSpan::try_from(lines).unwrap_err().code
}

#[test]
fn holds_one_line() {
    assert_eq!(LineSpan::try_from(1..=1).unwrap().range(), 1..=1);
}

#[test]
fn refuses_lines_from_zero() {
    assert_eq!(refusal_of(0..=2), Code::InvalidRange);
}

#[test]
fn refuses_lines_that_end_before_they_start() {
    assert_eq!(refusal_of(RangeInclusive::new(3, 2)), Code::InvalidRange);
}

mod when_a_view_sends_it {
    use super::*;

    #[test]
    fn reads_the_lines_the_view_wrote() {
        let sent = serde_json::json!({ "first": 3, "last": 5 });

        assert_eq!(
            serde_json::from_value::<LineSpan>(sent).unwrap(),
            LineSpan::try_from(3..=5).unwrap()
        );
    }

    #[test]
    fn refuses_what_is_no_span() {
        let sent = serde_json::json!({ "first": 3, "last": 2 });

        assert!(serde_json::from_value::<LineSpan>(sent).is_err());
    }
}
