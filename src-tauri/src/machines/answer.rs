//! What a machine's answer says when it is not the answer a question asked for: a
//! rejection, in the machine's words, or something the window cannot read.

use serde_json::Value;

/// Why an answer the window could not read failed.
pub(super) const NOT_UNDERSTOOD: &str = "it answered with something Trunk does not understand";

/// What a machine said when it rejected a question without saying why.
const UNSAID: &str = "it failed without saying why";

/// What a machine said when it rejected a question: the message of the error a
/// command rejects with, or the words of one that rejects with words alone.
pub(super) fn said(rejected: &Value) -> String {
    let Some(written) = rejected
        .as_str()
        .filter(|written| !written.trim().is_empty())
    else {
        return UNSAID.into();
    };

    match serde_json::from_str::<Value>(written) {
        Ok(Value::Object(error)) => error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or(UNSAID)
            .to_owned(),
        _ => written.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
}
