use std::io::Read;

use crate::common::serve::listener::Deadlines;
use crate::serve::fixtures::server::OWNER;
use crate::serve::fixtures::server::harness;

#[test]
fn a_listener_running_as_many_sessions_as_it_may_turns_the_next_upgrade_away() {
    let listening = harness().with_sessions_at_once(1).listen();
    let _first = listening.upgrade(OWNER).unwrap();

    let refused = listening.upgrade(OWNER).err();

    assert_eq!(refused, Some(429));
}

#[test]
fn a_listener_lets_an_upgrade_in_once_a_session_it_had_no_room_for_ends() {
    let mut listening = harness().with_sessions_at_once(1).listen();
    let mut first = listening.upgrade(OWNER).unwrap();
    let sessions = listening.sessions(1);

    first.close();
    listening.ended(sessions[0]);

    listening
        .upgrade(OWNER)
        .expect("the listener has room again");
}

#[test]
fn a_listener_closes_a_connection_whose_request_has_not_arrived_when_its_deadline_passes() {
    let mut listening = harness().listen_with(Deadlines::Told);
    let mut silent = listening.connect_saying_nothing();

    listening.passes("head");

    assert_eq!(silent.read(&mut [0; 1]).unwrap(), 0);
}

#[test]
fn a_listener_turns_away_a_connection_while_as_many_as_it_admits_at_once_wait() {
    let mut listening = harness().listen();
    let _waiting: Vec<_> = (0..8).map(|_| listening.connect_saying_nothing()).collect();

    let mut turned_away = listening.connect_saying_nothing();
    listening.says("turned away a connection");

    assert_eq!(turned_away.read(&mut [0; 1]).unwrap(), 0);
}
