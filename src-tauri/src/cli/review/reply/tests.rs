use super::ReplyText;

#[test]
fn reply_text_from_parts_accepts_exactly_the_two_shapes_clap_can_produce() {
    assert_eq!(
        ReplyText::from_parts(Some("hello".to_string()), false),
        Ok(ReplyText::Inline("hello".to_string())),
    );
    assert_eq!(ReplyText::from_parts(None, true), Ok(ReplyText::Stdin));
}

#[test]
fn reply_text_from_parts_refuses_the_combinations_clap_already_forbids() {
    assert!(ReplyText::from_parts(Some("hello".to_string()), true).is_err());
    assert!(ReplyText::from_parts(None, false).is_err());
}
