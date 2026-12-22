//! What a machine's answer says when it is not the answer a question asked for: a
//! rejection, in the machine's words, or something the window cannot read.

use serde_json::{Map, Value};

/// Why an answer the window could not read failed.
pub(super) const NOT_UNDERSTOOD: &str = "it answered with something Trunk does not understand";

/// What a machine said when it rejected a question without saying why.
const UNSAID: &str = "it failed without saying why";

/// What a machine said when it rejected a question: the message of the error a
/// command rejects with, which another machine's Trunk writes as JSON in a string, or
/// the words of one that rejects with words alone.
pub(super) fn said(rejected: &Value) -> String {
    match rejected {
        Value::Object(error) => message_of(error),
        Value::String(written) => match serde_json::from_str::<Value>(written) {
            Ok(Value::Object(error)) => message_of(&error),
            _ if written.trim().is_empty() => UNSAID.into(),
            _ => written.to_owned(),
        },
        _ => UNSAID.into(),
    }
}

fn message_of(error: &Map<String, Value>) -> String {
    error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or(UNSAID)
        .to_owned()
}

#[cfg(test)]
mod tests;
