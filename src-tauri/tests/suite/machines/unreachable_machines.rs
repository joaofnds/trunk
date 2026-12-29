use serde_json::Value;

use crate::machines::fixtures::answers::{machine_not_connected, machine_unreachable};
use crate::machines::fixtures::connections::not_connected_with_a_repository_open;
use crate::machines::fixtures::machine::{Delta, NEVER_ANSWERED};
use crate::machines::fixtures::notices::{connected, not_connected, replaced};
use crate::machines::fixtures::scripts::HANGS_UP;

#[test]
fn a_command_for_a_machine_that_is_not_connected_is_rejected_where_it_is_made() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, machine_not_connected());
    assert_eq!(delta.told_once(1), [not_connected(Some(NEVER_ANSWERED))]);
    assert_eq!(delta.heard().split_off(3), ["refused"]);
}

#[test]
fn a_first_command_for_a_machine_that_does_not_answer_is_rejected_with_why() {
    let delta = Delta::reachable();
    delta.stops_answering();

    let answer = delta.answer("open_repo", "/repository");

    assert_eq!(answer, machine_unreachable(NEVER_ANSWERED));
}

#[test]
fn a_machine_that_answers_again_is_connected_by_the_next_try() {
    let delta = not_connected_with_a_repository_open();
    delta.answers_again();

    delta.reconnect();

    let [replaced, reviews] = replaced("/repository");
    assert_eq!(delta.told().split_off(1), [replaced, reviews, connected()]);
    assert_eq!(
        delta.heard().split_off(3),
        ["refused", "connected", "open_repo /repository"]
    );
    assert_eq!(delta.answer("get_status", "/repository"), Ok(Value::Null));
}

#[test]
fn a_try_at_a_machine_that_is_connected_says_so_and_makes_no_connection() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();

    delta.reconnect();

    assert_eq!(delta.heard(), ["connected", "open_repo /repository"]);
    assert_eq!(delta.told(), [connected()]);
}

#[test]
fn a_try_at_a_machine_nothing_is_open_on_says_it_is_connected_and_makes_no_connection() {
    let delta = Delta::reachable();

    delta.reconnect();

    assert_eq!(delta.told(), [connected()]);
    assert_eq!(delta.heard(), Vec::<&str>::new());
}

#[test]
fn a_machine_that_still_does_not_answer_is_told_as_not_connected_after_each_try() {
    let delta = not_connected_with_a_repository_open();

    delta.reconnect();

    assert_eq!(
        delta.told(),
        [
            not_connected(Some(NEVER_ANSWERED)),
            not_connected(Some(NEVER_ANSWERED))
        ]
    );
}

#[test]
fn a_repository_closed_while_its_machine_is_not_connected_is_closed_at_once() {
    let delta = not_connected_with_a_repository_open();

    let closed = delta.answer("close_repo", "/repository");

    assert_eq!(closed, Ok(Value::Null));
    assert_eq!(delta.told().split_off(1), [connected()]);
    assert_eq!(delta.heard().split_off(3), ["refused"]);
}

#[test]
fn a_machine_left_with_nothing_open_while_not_connected_is_connected_by_its_next_request() {
    let delta = not_connected_with_a_repository_open();
    delta.answer("close_repo", "/repository").unwrap();
    delta.answers_again();

    let answer = delta.answer("get_status", "/other");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(
        delta.heard().split_off(3),
        ["refused", "connected", "get_status /other"]
    );
}

#[test]
fn a_repository_its_machine_was_too_far_away_to_open_is_opened_by_the_next_try() {
    let delta = Delta::reachable();
    delta.stops_answering();
    delta.answer("open_repo", "/repository").unwrap_err();
    delta.answers_again();

    delta.reconnect();

    let [replaced, reviews] = replaced("/repository");
    assert_eq!(
        delta.told(),
        [
            not_connected(Some(NEVER_ANSWERED)),
            replaced,
            reviews,
            connected()
        ]
    );
    assert_eq!(
        delta.heard(),
        ["refused", "connected", "open_repo /repository"]
    );
}

#[test]
fn a_repository_opened_while_its_machine_is_not_connected_is_opened_by_the_next_try() {
    let delta = not_connected_with_a_repository_open();
    delta.answer("open_repo", "/other").unwrap_err();
    delta.answers_again();

    delta.reconnect();

    assert_eq!(
        delta.heard().split_off(4),
        ["connected", "open_repo /other", "open_repo /repository"]
    );
}

#[test]
fn a_machine_too_far_away_to_open_a_repository_is_forgotten_once_that_is_closed() {
    let delta = Delta::reachable();
    delta.stops_answering();
    delta.answer("open_repo", "/repository").unwrap_err();

    let closed = delta.answer("close_repo", "/repository");

    assert_eq!(closed, Ok(Value::Null));
    assert_eq!(delta.told().split_off(1), [connected()]);
    assert_eq!(delta.heard(), ["refused"]);
}

#[test]
fn a_machine_too_far_away_for_another_command_is_not_waited_for() {
    let delta = Delta::reachable();
    delta.stops_answering();

    delta.answer("get_status", "/repository").unwrap_err();

    assert_eq!(delta.told(), Vec::<Value>::new());
}

#[test]
fn a_machine_whose_try_stopped_unexpectedly_is_connected_by_its_next_command() {
    let delta = not_connected_with_a_repository_open();
    delta.answers_again();
    delta.reconnect_stops_unexpectedly();

    let answer = delta.answer("get_status", "/repository");

    assert_eq!(answer, Ok(Value::Null));
}
