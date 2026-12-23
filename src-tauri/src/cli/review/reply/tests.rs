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
    // clap's own grammar never produces these two, but ReviewCmd::Reply's
    // fields carry no invariant of their own: a second, non-clap
    // construction site (a test, a future in-process caller) could still
    // reach here, and it must not have `text` silently win.
    assert!(ReplyText::from_parts(Some("hello".to_string()), true).is_err());
    assert!(ReplyText::from_parts(None, false).is_err());
}
