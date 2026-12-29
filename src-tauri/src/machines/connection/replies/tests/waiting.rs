use std::sync::{Arc, mpsc};

use serde_json::{Map, Value, json};

use crate::machines::connection::Connection;
use crate::machines::connection::fixture::Written;
use crate::machines::connection::link::Link;
use crate::machines::connection::replies::deliver;
use crate::machines::{Answer, Heard};
use crate::repo_changed::RepoChanged;
use crate::serve::wire::{self, RequestId};

pub(super) fn pushed(name: &str, payload: &RepoChanged) -> String {
    wire::event(wire::Event {
        name,
        payload: &serde_json::to_string(payload).unwrap(),
    })
}

pub(super) fn waiting_for_an_asset_then_a_command() -> (Link, Answers<Vec<u8>>, Answers<Value>) {
    let connection = Connection::over(Link::over(Written::default()), Value::Null, usize::MAX);
    let (served, bytes) = mpsc::channel();
    let (answered, answers) = mpsc::channel();
    connection.request_asset(
        "trunk-asset://a.png",
        Box::new(move |answer| served.send(answer).unwrap()),
    );
    connection.send(
        "get_status",
        Map::new(),
        Box::new(move |answer| answered.send(answer).unwrap()),
    );
    let link = Arc::into_inner(connection.link).unwrap();

    (link, bytes, answers)
}

pub(super) type Answers<T> = mpsc::Receiver<Result<T, Value>>;

pub(super) fn code_of<T: std::fmt::Debug>(answer: Result<T, Value>) -> String {
    answer.unwrap_err()["code"].as_str().unwrap().to_owned()
}

pub(super) fn answered_with(ok: &Value) -> Answer {
    let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();
    let reply = json!({ "id": 2, "ok": ok });

    deliver(
        format!("{reply}\n").as_bytes(),
        &link,
        |_| {},
        &Heard::default(),
    );

    answers.recv().unwrap()
}

pub(super) fn rejected_with(refusal: &wire::RequestRefusal<'_>) -> Value {
    let (link, _bytes, answers) = waiting_for_an_asset_then_a_command();

    deliver(
        format!("{}\n", wire::refused(Some(RequestId(2)), refusal)).as_bytes(),
        &link,
        |_| {},
        &Heard::default(),
    );

    answers.recv().unwrap().unwrap_err()
}
