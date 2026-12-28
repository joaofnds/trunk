use serde_json::Value;
use trunk_lib::machines::{Failure, Refused, Unreached};

use crate::machines::fixtures::machine::{Delta, NEVER_ANSWERED};
use crate::machines::fixtures::scripts::HANGS_UP;

#[test]
fn a_question_about_a_machine_is_asked_on_its_connection_and_opens_no_repository() {
    let delta = Delta::reachable();

    let asked = delta.ask("recent_repositories");
    let answered = delta.answer("get_status", "/repository");

    assert_eq!((asked, answered), (Ok(Ok(Value::Null)), Ok(Value::Null)));
    assert_eq!(
        delta.heard(),
        ["connected", "recent_repositories", "get_status /repository"]
    );
}

#[test]
fn a_question_for_a_machine_that_cannot_be_reached_is_refused_with_why() {
    let delta = Delta::reachable();
    delta.stops_answering();

    let asked = delta.ask("recent_repositories");

    assert_eq!(
        asked,
        Err(Refused::Unreached(Failure {
            why: NEVER_ANSWERED.into(),
            reason: Unreached::Other,
            needs_a_change: false,
        }))
    );
}

#[test]
fn a_question_for_a_machine_that_is_lost_is_refused_as_lost_and_tries_nothing() {
    let delta = Delta::reachable();
    delta.answer("open_repo", "/repository").unwrap();
    delta.stops_answering();
    delta.answer(HANGS_UP, "/repository").unwrap_err();
    let _ = delta.told_once(1);
    let tried = delta.heard().len();

    let asked = delta.ask("recent_repositories");

    assert_eq!(asked, Err(Refused::Lost));
    assert_eq!(delta.heard().len(), tried);
}
