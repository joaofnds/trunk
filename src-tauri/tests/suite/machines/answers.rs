use serde_json::{Value, json};

use crate::machines::fixtures::answers::connection_ended;
use crate::machines::fixtures::machine::Delta;
use crate::machines::fixtures::scripts::{
    A_MESSAGE_NAMING_AN_ASSET, HANGS_UP, MAX_REQUEST_BYTES, READS_A_MESSAGE,
};

#[test]
fn an_answer_reaches_the_window_as_the_server_wrote_it() {
    let delta = Delta::reachable();

    let message = delta.answer(READS_A_MESSAGE, "/repository");

    assert_eq!(message, Ok(json!(A_MESSAGE_NAMING_AN_ASSET)));
}

#[test]
fn a_write_over_the_servers_byte_limit_is_refused_without_sending_it() {
    let delta = Delta::reachable();
    let arguments = json!({
        "path": "tailnet://delta/repository",
        "subject": "update",
        "body": "é".repeat(MAX_REQUEST_BYTES / 2),
    });

    let refusal = delta.answer_to("create_commit", arguments).unwrap_err();
    let next = delta.answer("get_status", "/repository");

    assert_eq!(refusal["code"], "machine_refused");
    assert_eq!(next, Ok(Value::Null));
    assert_eq!(delta.heard(), ["connected", "get_status /repository"]);
}

#[test]
fn a_server_that_answers_what_nothing_asked_is_ended() {
    let delta = Delta::answering_what_nothing_asked();

    let waiting = delta.answer("get_status", "/repository");

    assert_eq!(waiting, connection_ended());
    delta.wait_for_its_server_to_end();
}

#[test]
fn a_command_waiting_when_its_connection_ends_is_rejected_and_sent_once() {
    let delta = Delta::reachable();

    let waiting = delta.answer(HANGS_UP, "/repository");
    let next = delta.answer("get_status", "/repository");

    assert_eq!(waiting, connection_ended());
    assert_eq!(next, Ok(Value::Null));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "hang_up /repository",
            "connected",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_connection_is_sent_beats_at_the_pace_its_servers_first_message_names() {
    let delta = Delta::answering_only_after_a_beat();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, Ok(Value::Null));
}
