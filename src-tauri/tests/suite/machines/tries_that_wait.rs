use serde_json::{Value, json};
use trunk_git::test_repo::DEADLINE;

use crate::machines::fixtures::answers::{machine_not_connected, machine_unreachable};
use crate::machines::fixtures::connections::{did_not_answer_in_time, tried_while_silent};
use crate::machines::fixtures::machine::Delta;
use crate::machines::fixtures::notices::{connected, not_connected};
use crate::machines::fixtures::scripts::HANGS_UP;

#[test]
fn a_first_command_for_a_machine_that_never_answers_is_rejected_once_its_try_has_had_its_time() {
    let delta = Delta::reachable();
    delta.goes_silent();
    let answer = delta.asks_and_is_left_waiting("open_repo", "/repository");

    delta.time_for_a_try_passes();

    assert_eq!(
        answer.recv_timeout(DEADLINE).unwrap(),
        machine_unreachable(&did_not_answer_in_time())
    );
}

#[test]
fn a_try_that_has_had_its_time_ends_its_server() {
    let delta = Delta::reachable();
    delta.goes_silent();
    let _answer = delta.asks_and_is_left_waiting("open_repo", "/repository");

    delta.time_for_a_try_passes();

    delta.wait_for_its_server_to_end();
}

#[test]
fn a_machine_that_goes_silent_is_told_as_not_connected_once_the_try_has_had_its_time() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.goes_silent();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    delta.wait_for_its_server_to_be_silent();

    delta.time_for_a_try_passes();

    assert_eq!(
        delta.told_once(2),
        [
            not_connected(None),
            not_connected(Some(&did_not_answer_in_time()))
        ]
    );
}

#[test]
fn a_try_that_waits_holds_up_no_command_for_another_machine() {
    let delta = Delta::reachable();
    delta.goes_silent();
    let _answer = delta.asks_and_is_left_waiting("open_repo", "/repository");

    let answer = delta.answer_to(
        "get_status",
        json!({ "path": "tailnet://gamma/repository" }),
    );

    assert_eq!(answer, Ok(Value::Null));
}

#[test]
fn a_command_for_a_machine_that_is_not_connected_is_rejected_at_once_while_a_try_at_it_waits() {
    let (delta, _over) = tried_while_silent();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, machine_not_connected());
}

#[test]
fn a_try_asked_for_while_one_waits_makes_no_second_connection() {
    let (delta, _over) = tried_while_silent();

    delta.reconnect();

    assert_eq!(delta.heard().split_off(3), ["refused", "silent"]);
}

#[test]
fn a_repository_closed_while_a_try_at_its_machine_waits_is_closed_at_once() {
    let (delta, _over) = tried_while_silent();

    let closed = delta.answer("close_repo", "/repository");

    assert_eq!(closed, Ok(Value::Null));
    assert_eq!(delta.told().split_off(1), Vec::<Value>::new());
}

#[test]
fn a_machine_left_with_nothing_open_while_it_is_tried_is_forgotten_when_the_try_is_given_up() {
    let (delta, over) = tried_while_silent();
    delta.answer("close_repo", "/repository").unwrap();

    delta.time_for_a_try_passes();
    over.recv_timeout(DEADLINE).unwrap();

    assert_eq!(delta.told().split_off(1), [connected()]);
}

#[test]
fn a_machine_forgotten_when_its_try_was_given_up_is_connected_by_its_next_request() {
    let (delta, over) = tried_while_silent();
    delta.answer("close_repo", "/repository").unwrap();
    delta.time_for_a_try_passes();
    over.recv_timeout(DEADLINE).unwrap();
    delta.answers_again();

    let answer = delta.answer("get_status", "/other");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(
        delta.heard().split_off(3),
        ["refused", "silent", "connected", "get_status /other"]
    );
}

#[test]
fn a_second_command_for_a_machine_at_its_first_try_is_sent_on_the_same_connection() {
    let delta = Delta::reachable();
    let (first, message) = delta.asks_and_the_first_message_is_kept_back("open_repo", "/a");

    let second = delta.sent("get_status", json!({ "path": "tailnet://delta/b" }));
    message.let_go();

    assert_eq!(first.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    assert_eq!(second.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    let mut heard = delta.heard();
    heard.sort();
    assert_eq!(heard, ["connected", "get_status /b", "open_repo /a"]);
}
