use serde_json::Value;
use serde_json::json;

use crate::common::serve::harness::ServeHarness;
use crate::common::serve::listener::Deadlines;
use crate::serve::fixtures::held_commit::commit_held_by_a_hook;
use crate::serve::fixtures::server::OWNER;
use crate::serve::fixtures::server::harness;
use crate::serve::fixtures::server::repository;

#[test]
fn a_listener_whose_trunk_was_updated_refuses_a_request_without_the_secret_as_not_through_serve() {
    let harness = harness();
    let listening = harness.listen_with(Deadlines::Told);
    harness.update_trunk();

    let refused = listening.upgrade_not_through_serve(OWNER).err();

    assert_eq!(refused, Some(404));
}

#[test]
fn a_listener_whose_trunk_was_updated_refuses_an_upgrade_from_another_login_as_such() {
    let harness = harness();
    let listening = harness.listen_with(Deadlines::Told);
    harness.update_trunk();

    let refused = listening.upgrade(Some("eve@example.com")).err();

    assert_eq!(refused, Some(403));
}

#[test]
fn a_listener_whose_trunk_was_updated_while_a_hook_holds_a_session_starts_again_once_its_wait_for_sessions_passes()
 {
    let repository = repository();
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);
    let mut viewer = listening.upgrade(OWNER).unwrap();
    let (hook, _commit) = commit_held_by_a_hook(&mut viewer, &repository);
    harness.update_trunk();
    let refused = listening.upgrade(OWNER).err();

    listening.passes("sessions");
    listening.listening_again();
    hook.let_go();

    assert_eq!(refused, Some(503));
    listening
        .upgrade(OWNER)
        .expect("the new Trunk lets the owner in");
}

#[test]
fn a_listener_whose_trunk_was_updated_starts_again_only_once_its_sessions_have_ended() {
    let repository = repository();
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);
    let mut viewer = listening.upgrade(OWNER).unwrap();
    let (hook, _commit) = commit_held_by_a_hook(&mut viewer, &repository);
    let session = listening.sessions(1)[0];
    harness.update_trunk();
    let refused = listening.upgrade(OWNER).err();

    hook.let_go();
    let said = listening.listening_again();

    let ended = format!("session {session} ended");
    assert_eq!(refused, Some(503));
    assert!(said.iter().any(|line| line.starts_with(&ended)), "{said:?}");
}

#[test]
fn a_listener_whose_trunk_was_updated_refuses_the_next_upgrade_and_starts_again_as_the_new_one() {
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);
    harness.update_trunk();

    let refused = listening.upgrade(OWNER).err();
    listening.listening_again();
    let _viewer = listening
        .upgrade(OWNER)
        .expect("the new Trunk lets the owner in");
    let session = listening.sessions(1)[0];

    assert_eq!(refused, Some(503));
    assert!(
        listening.server.is_parent_of(session),
        "the process started is the one listening again"
    );
}

#[test]
fn a_listener_whose_trunk_was_updated_while_no_session_runs_starts_again_once_it_looks() {
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);
    harness.update_trunk();

    listening.looks();
    listening.listening_again();

    listening
        .upgrade(OWNER)
        .expect("the new Trunk lets the owner in, with no refusal first");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_a_session_runs_keeps_serving_it_once_it_looks() {
    let repository = repository();
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);
    let mut viewer = listening.upgrade(OWNER).unwrap();
    harness.update_trunk();

    listening.looks();
    listening.says("updated, starts again once no viewer is served or let in");
    let opened = viewer.call("open_repo", json!({ "path": repository.path() }));

    assert_eq!(opened, Value::Null, "the session still answers");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_a_session_ran_starts_again_once_it_looks_after_the_session_ends()
 {
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);
    let mut viewer = listening.upgrade(OWNER).unwrap();
    let session = listening.sessions(1)[0];
    harness.update_trunk();
    listening.looks();
    listening.says("updated, starts again once no viewer is served or let in");
    viewer.close();
    listening.ended(session);

    listening.looks();
    listening.listening_again();

    listening
        .upgrade(OWNER)
        .expect("the new Trunk lets the owner in, with no refusal first");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_it_checks_an_upgrade_answers_it_before_starting_again()
{
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);
    listening.tailscale.hold();
    let upgrading = listening.upgrade_waiting(OWNER);
    listening.tailscale.wait_until_asked();
    harness.update_trunk();

    listening.looks();
    listening.says("updated, starts again once no viewer is served or let in");
    listening.tailscale.let_go();
    let refused = upgrading.answered().err();
    listening.listening_again();

    assert_eq!(refused, Some(503), "the viewer is told why, not cut off");
}

#[test]
fn a_listener_whose_trunk_was_not_updated_keeps_listening_once_it_looks() {
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);

    listening.looks();

    listening
        .upgrade(OWNER)
        .expect("the listener lets the owner in where it listened");
}

#[test]
fn a_listener_whose_trunk_was_updated_while_a_session_runs_says_it_waits_once_however_often_it_looks()
 {
    let harness = harness();
    let mut listening = harness.listen_with(Deadlines::Told);
    let _viewer = listening.upgrade(OWNER).unwrap();
    harness.update_trunk();

    listening.looks();
    listening.looks();
    listening.looks();

    let waits = listening
        .said()
        .iter()
        .filter(|line| line.starts_with("updated, starts again"))
        .count();
    assert_eq!(waits, 1, "{:?}", listening.said());
}

#[test]
fn a_build_during_a_test_leaves_its_listener_serving() {
    let target = tempfile::tempdir().unwrap();
    let built = target.path().join("trunk");
    std::fs::copy(env!("CARGO_BIN_EXE_trunk"), &built).unwrap();
    let listening = ServeHarness::setup(&built).listen();

    std::fs::remove_file(&built).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_trunk"), &built).unwrap();

    listening
        .upgrade(OWNER)
        .expect("the listener still lets the owner in");
}
