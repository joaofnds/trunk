use serde_json::Value;

use crate::machines::fixtures::machine::Delta;
use crate::machines::fixtures::notices::replaced;
use crate::machines::fixtures::scripts::{HANGS_UP, MAX_REQUEST_BYTES};

/// What a second connection is sent after the window opened a repository and closed
/// it with `closes` on the first.
fn heard_after_closing_with(closes: &str) -> Vec<String> {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(closes, "/repository").unwrap();
    delta.answer(HANGS_UP, "/other").unwrap_err();

    delta.answer("get_status", "/other").unwrap();

    delta.heard().split_off(5)
}

#[test]
fn a_new_connection_opens_the_repository_the_window_has_open_before_it_answers() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard(),
        [
            "connected",
            "open_repo /repository",
            "hang_up /repository",
            "connected",
            "open_repo /repository",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_tells_the_window_the_server_of_each_repository_it_opened_was_replaced() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(delta.told(), replaced("/repository"));
}

#[test]
fn a_new_connection_hides_the_refs_the_window_hid_before_it_answers() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(4),
        [
            "connected",
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/topic",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_hides_only_what_the_window_hid_last() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.hide("/repository", "refs/heads/other").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(6),
        [
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/other",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_keeps_the_last_refs_sent_before_an_oversized_change() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta
        .hide("/repository", &"x".repeat(MAX_REQUEST_BYTES))
        .unwrap_err();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(4),
        [
            "connected",
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/topic",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_repository_the_window_opens_again_keeps_the_refs_it_hid() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer(HANGS_UP, "/repository").unwrap_err();

    delta.answer("get_status", "/repository").unwrap();

    assert_eq!(
        delta.heard().split_off(6),
        [
            "open_repo /repository",
            "set_ref_visibility /repository hiding refs/heads/topic",
            "get_status /repository"
        ]
    );
}

#[test]
fn a_new_connection_leaves_a_repository_the_window_closed_unopened() {
    assert_eq!(
        heard_after_closing_with("close_repo"),
        ["get_status /other"]
    );
}

#[test]
fn a_new_connection_leaves_a_repository_the_window_force_closed_unopened() {
    assert_eq!(
        heard_after_closing_with("force_close_repo"),
        ["get_status /other"]
    );
}

#[test]
fn a_new_connection_leaves_a_repository_closed_before_its_refs_were_hidden_unopened() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.answer("close_repo", "/repository").unwrap();
    delta.hide("/repository", "refs/heads/topic").unwrap();
    delta.answer(HANGS_UP, "/other").unwrap_err();

    delta.answer("get_status", "/other").unwrap();

    assert_eq!(delta.heard().split_off(6), ["get_status /other"]);
}

#[test]
fn a_repository_closed_on_a_machine_the_window_has_nothing_open_on_makes_no_connection() {
    let delta = Delta::reachable();

    let answer = delta.answer("force_close_repo", "/repository");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(delta.heard(), Vec::<String>::new());
}

#[test]
fn a_repository_closed_where_the_window_has_another_open_is_not_sent_to_the_machine() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/a").unwrap();

    let answer = delta.answer("close_repo", "/b");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(delta.heard(), ["connected", "open_repo /a"]);
}
