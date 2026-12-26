mod delta;

use trunk_git::error::Code;

use serde_json::{Map, json};

use super::connection::rejection;
use super::refused::not_connected;
use super::*;
use delta::{DeltaNotAnswering, request, told_not_connected};

#[test]
#[cfg(unix)]
fn a_command_made_before_its_ended_connection_is_acted_on_is_rejected_as_not_connected() {
    let delta = DeltaNotAnswering::just_ended();

    let answer = delta.answer("get_status");

    assert_eq!(answer, Err(not_connected("delta")));
    assert_eq!(delta.told(), [told_not_connected()]);
}

#[test]
#[cfg(unix)]
fn a_connection_a_command_found_ended_is_tried_once_for_both() {
    let delta = DeltaNotAnswering::just_ended();
    delta.answer("get_status").unwrap_err();

    delta.its_end_is_acted_on();

    assert_eq!(delta.tries(), 1);
    assert_eq!(delta.told(), [told_not_connected()]);
}

#[test]
#[cfg(unix)]
fn a_repository_closed_before_its_ended_connection_is_acted_on_is_closed() {
    let delta = DeltaNotAnswering::just_ended();

    let answer = delta.answer("close_repo");

    assert_eq!(answer, Ok(Value::Null));
    assert_eq!(
        delta.told(),
        [
            told_not_connected(),
            json!({ "machine": "delta", "connected": true, "reason": null, "needs_a_change": false })
        ]
    );
}

#[test]
#[cfg(unix)]
fn a_machine_whose_first_try_fails_is_not_kept() {
    let delta = DeltaNotAnswering::never_reached();

    delta.answer("get_status").unwrap_err();

    assert!(
        delta
            .machines
            .connections
            .reached
            .lock()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_trunk_on_a_machine_without_tailscale_reaches_no_machine() {
    let machines = Machines::new(
        Settings::from_environment(|_| None, |_| false),
        Deadline::told_by(drop),
    );
    let (answered, answers) = mpsc::channel();

    machines.send(
        request("get_status"),
        |_| {},
        move |answer| answered.send(answer).unwrap(),
    );

    assert_eq!(
        answers.recv().unwrap(),
        Err(rejection(
            Code::MachinesUnavailable,
            "Tailscale is not installed on this machine, so Trunk reaches no other machine."
        ))
    );
}

#[test]
fn a_question_on_a_machine_without_tailscale_is_refused_as_unavailable() {
    let machines = Machines::new(
        Settings::from_environment(|_| None, |_| false),
        Deadline::told_by(drop),
    );

    let asked = machines.ask(
        Question {
            machine: "delta",
            command: "recent_repositories",
            arguments: Map::new(),
        },
        |_| {},
        |_| {},
    );

    assert_eq!(asked, Err(Refused::Unavailable));
}
