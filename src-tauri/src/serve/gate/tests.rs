use super::*;

fn admitted(gate: &Arc<Gate>) -> Place {
    gate.admit()
        .unwrap_or_else(|refused| panic!("the gate is {refused:?}"))
}

fn ended(gate: &Gate) -> bool {
    gate.counts().ended()
}

#[test]
fn admits_requests_up_to_the_bound_and_refuses_the_next() {
    let gate = Gate::new(2);
    let _first = admitted(&gate);
    let _second = admitted(&gate);

    let third = gate.admit();

    assert_eq!(third.err(), Some(NotAdmitted::Full));
}

#[test]
fn a_request_keeps_its_place_after_its_command_has_answered() {
    let gate = Gate::new(1);
    let mut place = admitted(&gate);

    place.finished();

    assert_eq!(gate.admit().err(), Some(NotAdmitted::Full));
}

#[test]
fn a_place_given_up_is_free_for_the_next_request() {
    let gate = Gate::new(1);
    let place = admitted(&gate);

    drop(place);

    assert!(gate.admit().is_ok());
}

#[test]
fn a_closed_gate_admits_nothing() {
    let gate = Gate::new(1);

    gate.close();

    assert_eq!(gate.admit().err(), Some(NotAdmitted::Closed));
}

#[test]
fn an_open_gate_has_not_ended() {
    let gate = Gate::new(1);

    assert!(!ended(&gate));
}

#[test]
fn a_closed_gate_with_nothing_admitted_has_ended() {
    let gate = Gate::new(1);

    gate.close();

    assert!(ended(&gate));
}

#[test]
fn a_closed_gate_has_not_ended_while_a_command_runs() {
    let gate = Gate::new(1);
    let _place = admitted(&gate);

    gate.close();

    assert!(!ended(&gate));
}

#[test]
fn a_closed_gate_has_not_ended_while_a_reply_is_owed_after_its_place_was_given_up() {
    let gate = Gate::new(1);
    let place = admitted(&gate);
    let _owed = gate.owe();
    drop(place);

    gate.close();

    assert!(!ended(&gate));
}

#[test]
fn a_closed_gate_has_ended_once_nothing_is_owed() {
    let gate = Gate::new(1);
    let place = admitted(&gate);
    let owed = gate.owe();
    drop(place);
    gate.close();

    drop(owed);

    assert!(ended(&gate));
}

#[test]
fn what_is_owed_to_nobody_who_can_read_it_does_not_keep_the_gate_from_ending() {
    let gate = Gate::new(1);
    let _owed = gate.owe();
    gate.close();

    gate.abandon();

    assert!(ended(&gate));
}

#[test]
fn a_running_command_keeps_the_gate_from_ending_when_nobody_can_read_its_reply() {
    let gate = Gate::new(1);
    let _place = admitted(&gate);
    gate.close();

    gate.abandon();

    assert!(!ended(&gate));
}

#[test]
fn a_waiter_is_let_go_when_the_gate_ends() {
    let gate = Gate::new(1);
    let owed = gate.owe();
    gate.close();
    let waiting = Arc::clone(&gate);
    let waiter = std::thread::spawn(move || waiting.wait_until_ended());

    drop(owed);

    waiter.join().unwrap();
}
