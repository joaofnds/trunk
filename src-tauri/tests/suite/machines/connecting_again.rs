use serde_json::{Value, json};
use trunk_git::test_repo::DEADLINE;

use crate::machines::fixtures::answers::machine_not_connected;
use crate::machines::fixtures::connections::{
    connected_again_up_to_its_first_message, connected_again_up_to_its_second_repository,
    connected_again_while_a_repository_never_opens, not_connected_with_a_repository_open,
    silent_while_connected_again, tried_while_silent,
};
use crate::machines::fixtures::machine::Delta;
use crate::machines::fixtures::notices::{connected, not_connected, replaced};
use crate::machines::fixtures::scripts::HANGS_UP;

#[test]
fn a_command_made_while_a_new_connection_opens_the_repositories_is_answered_on_it() {
    let (delta, opening) = connected_again_up_to_its_second_repository();

    let answer = delta.sent("get_status", json!({ "path": "tailnet://delta/a" }));
    opening.let_go();

    assert_eq!(answer.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    assert_eq!(
        delta.heard().split_off(5),
        ["connected", "open_repo /a", "open_repo /b", "get_status /a"]
    );
}

#[test]
fn a_repository_closed_while_a_new_connection_opens_the_repositories_is_closed_on_it() {
    let (delta, opening) = connected_again_up_to_its_second_repository();

    let closed = delta.sent("close_repo", json!({ "path": "tailnet://delta/b" }));
    opening.let_go();

    assert_eq!(closed.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    assert_eq!(
        delta.heard().split_off(5),
        ["connected", "open_repo /a", "open_repo /b", "close_repo /b"]
    );
}

#[test]
fn a_repository_that_never_opens_again_holds_up_no_command_for_another() {
    let delta = connected_again_while_a_repository_never_opens();

    let answer = delta.sent("get_status", json!({ "path": "tailnet://delta/b" }));
    delta.time_for_an_opening_passes();

    assert_eq!(answer.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    let mut heard = delta.heard().split_off(4);
    heard.retain(|command| command.ends_with(" /b"));
    assert_eq!(heard, ["open_repo /b", "get_status /b"]);
}

#[test]
fn a_repository_that_opens_after_its_time_has_passed_is_told_of_again() {
    let delta = connected_again_while_a_repository_never_opens();
    delta.time_for_an_opening_passes();
    let ([replaced_a, _], [replaced_b, reviews]) = (replaced("/a"), replaced("/b"));
    delta.told_once(3);

    delta.finishes_the_opening_at_its_next_command();
    delta.answer("get_status", "/b").unwrap();

    assert_eq!(
        delta.told_once(4),
        [replaced_a.clone(), replaced_b, reviews, replaced_a]
    );
}

#[test]
fn a_try_at_connecting_again_that_outlasts_its_grace_is_told_as_not_connected_with_no_reason() {
    let delta = silent_while_connected_again();

    delta.grace_for_a_try_passes();

    assert_eq!(delta.told(), [not_connected(None)]);
}

#[test]
fn a_command_is_rejected_where_it_is_made_once_a_try_at_connecting_again_outlasted_its_grace() {
    let delta = silent_while_connected_again();
    delta.grace_for_a_try_passes();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, machine_not_connected());
}

#[test]
fn a_command_that_waits_for_a_try_at_connecting_again_is_rejected_when_its_grace_runs_out() {
    let delta = not_connected_with_a_repository_open();
    delta.answers_again();
    delta.reconnect_stops_unexpectedly();
    delta.goes_silent();
    let answer = delta.asks_and_is_left_waiting("get_status", "/repository");

    delta.grace_for_a_try_passes();

    assert_eq!(
        answer.recv_timeout(DEADLINE).unwrap(),
        machine_not_connected()
    );
}

#[test]
fn a_machine_told_as_not_connected_at_the_grace_is_told_as_connected_once_its_server_answers() {
    let (delta, message) = connected_again_up_to_its_first_message();
    delta.grace_for_a_try_passes();

    message.let_go();

    let [replaced, reviews] = replaced("/repository");
    assert_eq!(
        delta.told_once(4),
        [not_connected(None), replaced, reviews, connected()]
    );
    assert_eq!(delta.answer("get_status", "/repository"), Ok(Value::Null));
}

#[test]
fn a_connection_made_again_within_its_grace_tells_the_window_nothing_of_the_machine() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(delta.told(), replaced("/repository"));
}

#[test]
fn a_try_whose_server_answered_is_not_told_as_not_connected_when_its_grace_runs_out() {
    let (delta, opening) = connected_again_up_to_its_second_repository();

    delta.grace_for_a_try_passes();
    let answer = delta.sent("get_status", json!({ "path": "tailnet://delta/a" }));
    opening.let_go();

    assert_eq!(answer.recv_timeout(DEADLINE).unwrap(), Ok(Value::Null));
    let ([replaced_a, _], [replaced_b, reviews]) = (replaced("/a"), replaced("/b"));
    assert_eq!(
        delta.told().split_off(1),
        [replaced_a, replaced_b, reviews, connected()]
    );
}

#[test]
fn a_first_try_at_a_machine_that_outlasts_its_grace_tells_the_window_nothing() {
    let delta = Delta::reachable();
    delta.goes_silent();
    let _answer = delta.asks_and_is_left_waiting("open_repo", "/repository");

    delta.grace_for_a_try_passes();

    assert_eq!(delta.told(), Vec::<Value>::new());
}

#[test]
fn a_try_the_window_asked_for_that_outlasts_its_grace_tells_the_window_nothing_more() {
    let (delta, _over) = tried_while_silent();

    delta.grace_for_a_try_passes();

    assert_eq!(delta.told().split_off(1), Vec::<Value>::new());
}

#[test]
fn the_grace_of_a_try_that_is_over_tells_the_window_nothing_of_the_try_made_after_it() {
    let delta = silent_while_connected_again();

    delta.grace_for_its_first_try_passes();

    assert_eq!(delta.told(), Vec::<Value>::new());
}
