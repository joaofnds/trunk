use serde_json::json;

use super::*;

#[test]
fn a_rejection_with_no_words_says_it_failed_without_saying_why() {
    assert_eq!(
        (said(&json!("")), said(&json!("  ")), said(&json!(7))),
        (UNSAID.into(), UNSAID.into(), UNSAID.into())
    );
}

#[test]
fn an_error_with_no_message_says_it_failed_without_saying_why() {
    assert_eq!(said(&json!(r#"{"code":"command_failed"}"#)), UNSAID);
}

#[test]
fn a_rejection_by_this_trunk_says_its_message() {
    let rejected = json!({ "code": "machine_unreachable", "message": "Could not connect" });

    assert_eq!(said(&rejected), "Could not connect");
}

#[test]
fn a_rejection_in_plain_words_says_those_words() {
    let rejected = Value::String("/Users/ada/gone does not exist".into());

    assert_eq!(said(&rejected), "/Users/ada/gone does not exist");
}

#[test]
fn a_rejection_in_words_that_read_as_a_number_says_those_words() {
    assert_eq!(said(&Value::String("404".into())), "404");
}
