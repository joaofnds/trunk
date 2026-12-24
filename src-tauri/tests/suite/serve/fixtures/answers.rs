use serde_json::Value;

use crate::common::context::TestContext;
use crate::common::serve::answer::Answer;

pub(crate) fn strings<'a>(rows: &'a Value, field: &str) -> Vec<&'a str> {
    rows.as_array()
        .unwrap_or_else(|| panic!("no rows in {rows}"))
        .iter()
        .map(|row| row[field].as_str().unwrap())
        .collect()
}

pub(crate) fn refused(code: &str) -> Answer {
    Answer::Refused { code: code.into() }
}

pub(crate) fn neither_events_nor_beats(messages: &[Value]) -> Vec<Value> {
    let said_to_a_request = messages
        .iter()
        .filter(|m| m.get("event").is_none() && m.get("beat").is_none());
    said_to_a_request.cloned().collect()
}

pub(crate) fn head(repository: &TestContext) -> String {
    let repo = repository.repo();
    repo.head().unwrap().target().unwrap().to_string()
}

pub(crate) fn stdout(output: &std::process::Output) -> String {
    assert!(output.status.success(), "trunk failed: {output:?}");
    String::from_utf8(output.stdout.clone()).unwrap()
}
