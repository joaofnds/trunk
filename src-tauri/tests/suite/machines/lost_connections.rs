use crate::machines::fixtures::machine::{Delta, NEVER_ANSWERED};
use crate::machines::fixtures::notices::{not_connected, replaced};
use crate::machines::fixtures::scripts::HANGS_UP;

#[test]
fn a_connection_that_ends_while_its_machine_answers_is_made_again_with_no_request() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();

    delta.answer(HANGS_UP, "/repository").unwrap_err();

    assert_eq!(delta.told_once(2), replaced("/repository"));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected",
            "open_repo /repository"
        ]
    );
}

#[test]
fn a_connection_that_carries_nothing_for_too_long_is_ended_and_made_again() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();

    delta.silence_passes();

    assert_eq!(delta.told_once(2), replaced("/repository"));
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "connected",
            "open_repo /repository"
        ]
    );
}

#[test]
fn a_machine_whose_connection_carries_nothing_for_too_long_and_that_does_not_answer_is_told_as_not_connected()
 {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();

    delta.silence_passes();

    assert_eq!(delta.told_once(1), [not_connected(Some(NEVER_ANSWERED))]);
}

#[test]
fn a_machine_that_stops_answering_is_told_as_not_connected_with_why() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();

    delta.answer(HANGS_UP, "/repository").unwrap_err();

    assert_eq!(delta.told_once(1), [not_connected(Some(NEVER_ANSWERED))]);
}

#[test]
fn a_connection_made_with_no_request_that_ends_before_one_is_not_made_again_at_once() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.ends_each_connection_once_made();

    delta.answer(HANGS_UP, "/repository").unwrap_err();

    assert_eq!(delta.told_once(3).split_off(2), [not_connected(None)]);
    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected"
        ]
    );
}
