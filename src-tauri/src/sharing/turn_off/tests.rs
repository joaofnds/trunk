use std::path::Path;
use std::time::SystemTime;

use super::*;
use crate::serve::last_exit;
use crate::sharing::fixture::{
    Fake, Mac, PROGRAM, activity, blocked_by, home, hurried, on, patient, secret, sharable,
};
use crate::sharing::state::Kind;
use crate::sharing::system::Listener;

#[tokio::test]
async fn turning_off_a_listener_running_the_program_the_plist_names_keeps_its_files_until_it_ends()
{
    let earlier = Path::new("/Applications/Old Trunk.app/Contents/MacOS/trunk");
    let home = home().with_plist_running(earlier).with_secret();
    let fake = Fake::of(Mac {
        listener: Listener::Program(earlier.into()),
        looks_to_end: 2,
        ..on()
    });

    let turned = turn_off(&activity(), &fake, &home.host(), &hurried()).await;

    assert_eq!(turned.left, ["the listener, which did not stop in time"]);
    assert!(home.places.plist.exists());
    assert!(home.places.secret.exists());
}

#[tokio::test]
async fn turning_off_leaves_a_mapping_of_the_port_it_did_not_add() {
    let home = home();
    let elsewhere = "http://127.0.0.1:3773";
    let fake = Fake::of(Mac {
        mapping: Some(elsewhere.into()),
        ..sharable()
    });

    turn_off(&activity(), &fake, &home.host(), &patient()).await;

    assert_eq!(fake.mac().mapping.as_deref(), Some(elsewhere));
    assert_eq!(fake.calls(), Vec::<&str>::new());
}

#[tokio::test]
async fn turning_off_removes_the_mapping_before_stopping_the_listener_and_then_its_files() {
    let home = home().with_plist();
    last_exit::write(
        &home.places.last_exit,
        SystemTime::UNIX_EPOCH,
        "ended when told to",
    )
    .unwrap();
    std::fs::write(&home.places.refusals, "0 it was no WebSocket upgrade\n").unwrap();
    secret().write(&home.places.secret).unwrap();
    let fake = Fake::of(on());

    let turned = turn_off(&activity(), &fake, &home.host(), &patient()).await;

    assert_eq!(fake.calls(), ["unmap", "bootout"]);
    assert_eq!(turned.state.sharing, Kind::Off);
    assert!(turned.left.is_empty(), "{:?}", turned.left);
    assert!(!home.places.plist.exists());
    assert!(!home.places.last_exit.exists());
    assert!(!home.places.refusals.exists());
    assert!(!home.places.secret.exists());
}

#[tokio::test]
async fn a_listener_that_does_not_stop_leaves_its_plist_and_says_so() {
    let home = home().with_plist();
    let fake = Fake::of(Mac {
        stops: false,
        ..on()
    });

    let turned = turn_off(&activity(), &fake, &home.host(), &hurried()).await;

    assert_eq!(turned.left, ["the listener, which did not stop in time"]);
    assert!(home.places.plist.exists());
    assert!(turned.state.can_turn_off);
}

#[tokio::test]
async fn turning_off_removes_the_listeners_files_only_once_its_process_has_ended() {
    let home = home().with_plist();
    secret().write(&home.places.secret).unwrap();
    let fake = Fake::of(Mac {
        looks_to_end: 2,
        exits_with: Some("ended when told to"),
        ..on()
    })
    .writing_its_last_exit_to(&home.places.last_exit);

    let turned = turn_off(&activity(), &fake, &home.host(), &patient()).await;

    assert_eq!(turned.state.sharing, Kind::Off);
    assert!(turned.left.is_empty(), "{:?}", turned.left);
    assert!(!home.places.last_exit.exists());
    assert!(!home.places.secret.exists());
}

#[tokio::test]
async fn turning_off_with_no_job_loaded_removes_the_files_and_leaves_a_listener_it_did_not_start() {
    let home = home().with_plist().with_secret();
    let fake = Fake::of(Mac {
        loaded: false,
        listener: Listener::Program(PROGRAM.into()),
        mapping: Some(home.mapped()),
        ..sharable()
    });

    let turned = turn_off(&activity(), &fake, &home.host(), &hurried()).await;

    assert!(turned.left.is_empty(), "{:?}", turned.left);
    assert!(!home.places.plist.exists());
    assert_eq!(turned.state.sharing, blocked_by(PROGRAM));
}

#[tokio::test]
async fn turning_off_that_cannot_tell_whether_the_job_runs_says_so_once_and_keeps_the_files() {
    let home = home().with_plist().with_secret();
    let fake = Fake::of(Mac {
        failing: &["loaded"],
        ..on()
    });

    let turned = turn_off(&activity(), &fake, &home.host(), &hurried()).await;

    assert_eq!(turned.left, ["the listener's job: loaded failed"]);
    assert!(home.places.plist.exists());
    assert!(home.places.secret.exists());
}

#[tokio::test]
async fn turning_off_goes_on_when_the_mapping_cannot_be_removed() {
    let home = home().with_plist();
    let fake = Fake::of(Mac {
        failing: &["unmap"],
        ..on()
    });

    let turned = turn_off(&activity(), &fake, &home.host(), &patient()).await;

    assert_eq!(fake.calls(), ["unmap", "bootout"]);
    assert_eq!(turned.left, ["the Serve mapping: unmap failed"]);
    assert!(!home.places.plist.exists());
    assert!(!home.places.secret.exists());
}
