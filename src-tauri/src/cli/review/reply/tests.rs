use super::{Given, ReplyText};

#[test]
fn reply_text_from_parts_accepts_exactly_the_two_shapes_clap_can_produce() {
    assert_eq!(
        ReplyText::try_from(Given {
            text: Some("hello".to_string()),
            stdin: false
        }),
        Ok(ReplyText::Inline("hello".to_string())),
    );
    assert_eq!(
        ReplyText::try_from(Given {
            text: None,
            stdin: true
        }),
        Ok(ReplyText::Stdin)
    );
}

#[test]
fn reply_text_from_parts_refuses_the_combinations_clap_already_forbids() {
    assert!(
        ReplyText::try_from(Given {
            text: Some("hello".to_string()),
            stdin: true
        })
        .is_err()
    );
    assert!(
        ReplyText::try_from(Given {
            text: None,
            stdin: false
        })
        .is_err()
    );
}
