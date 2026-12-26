use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use super::*;
use crate::serve::last_exit;
use crate::sharing::Waits;
use crate::sharing::agent;
use crate::sharing::fixture::{
    Fake, Mac, PROGRAM, activity, at_once, home, hurried, hurried_to_listen, on, patient, secret,
    sharable,
};

#[tokio::test]
async fn turning_on_starts_the_listener_before_serve_maps_the_port_to_it() {
    let home = home();
    let fake = Fake::of(sharable());

    let state = turn_on(&activity(), &fake, &home.host(), &secret(), &patient())
        .await
        .unwrap();

    assert_eq!(state.sharing, Kind::On);
    assert_eq!(fake.calls(), ["bootstrap", "map"]);
    let written = std::fs::read(&home.places.plist).unwrap();
    assert_eq!(agent::program_of(&written), Some(PathBuf::from(PROGRAM)));
}

#[tokio::test]
async fn turning_on_maps_the_port_to_the_listener_behind_a_secret_it_writes_first() {
    let home = home();
    let fake = Fake::of(sharable());
    let secret = secret();

    turn_on(&activity(), &fake, &home.host(), &secret, &patient())
        .await
        .unwrap();

    assert_eq!(fake.mac().mapping, Some(secret.target(TARGET)));
    assert_eq!(Secret::read(&home.places.secret), Some(secret));
}

#[tokio::test]
async fn turning_on_again_unmaps_the_earlier_secret_before_the_listener_reloads() {
    let home = home().with_plist();
    let fake = Fake::of(Mac {
        listener: Listener::Nobody,
        ..on()
    });
    let secret = secret();

    turn_on(&activity(), &fake, &home.host(), &secret, &patient())
        .await
        .unwrap();

    assert_eq!(fake.calls(), ["unmap", "bootout", "bootstrap", "map"]);
    assert_eq!(fake.mac().mapping, Some(secret.target(TARGET)));
}

#[tokio::test]
async fn turning_on_hands_the_listener_the_folder_its_secret_is_written_to() {
    let home = home();

    turn_on(
        &activity(),
        &Fake::of(sharable()),
        &home.host(),
        &secret(),
        &patient(),
    )
    .await
    .unwrap();

    let agent: plist::Value = plist::from_file(&home.places.plist).unwrap();
    let handed = agent
        .as_dictionary()
        .and_then(|agent| agent.get("EnvironmentVariables")?.as_dictionary())
        .and_then(|environment| environment.get("TRUNK_DATA_DIR")?.as_string());
    assert_eq!(handed.map(PathBuf::from), Some(home.places.data.clone()));
}

#[tokio::test]
async fn turning_on_that_cannot_stop_the_earlier_listener_keeps_its_secret() {
    let home = home().with_plist();
    let earlier = secret();
    earlier.write(&home.places.secret).unwrap();
    let fake = Fake::of(Mac {
        listener: Listener::Nobody,
        failing: &["unmap"],
        ..on()
    });

    let refused = turn_on(&activity(), &fake, &home.host(), &secret(), &patient()).await;

    assert_eq!(refused.unwrap_err().message, "unmap failed");
    assert_eq!(Secret::read(&home.places.secret), Some(earlier));
}

#[tokio::test]
async fn turning_on_does_not_report_the_stopped_listeners_last_exit_as_the_new_ones() {
    let home = home().with_plist();
    let fake = Fake::of(Mac {
        listener: Listener::Nobody,
        looks_to_end: 1,
        looks_to_answer: 1,
        exits_with: Some("ended when told to"),
        ..on()
    })
    .writing_its_last_exit_to(&home.places.last_exit);

    let refused = turn_on(
        &activity(),
        &fake,
        &home.host(),
        &secret(),
        &hurried_to_listen(),
    )
    .await;

    assert_eq!(
        refused.unwrap_err().message,
        "The listener is not answering: it did not start in time"
    );
}

#[tokio::test]
async fn the_wait_for_the_listener_to_answer_starts_once_launchd_has_its_job() {
    let home = home().with_plist();
    let fake = Fake::of(Mac {
        listener: Listener::Nobody,
        ..on()
    });
    let calls_when_asked = Mutex::new(Vec::new());
    let waits = Waits {
        look_again: at_once,
        deadline: |wait| {
            if wait == Wait::Listening {
                *calls_when_asked.lock().unwrap() = fake.calls();
            }
            std::future::pending::<()>()
        },
    };

    turn_on(&activity(), &fake, &home.host(), &secret(), &waits)
        .await
        .unwrap();

    assert_eq!(
        calls_when_asked.into_inner().unwrap(),
        ["unmap", "bootout", "bootstrap"]
    );
}

#[tokio::test]
async fn turning_on_maps_the_port_only_once_the_listener_answers() {
    let home = home();
    let fake = Fake::of(Mac {
        looks_to_answer: 3,
        ..sharable()
    });

    turn_on(&activity(), &fake, &home.host(), &secret(), &patient())
        .await
        .unwrap();

    assert_eq!(
        fake.mac().listening_when_mapped,
        Some(Listener::Program(PROGRAM.into()))
    );
}

#[tokio::test]
async fn turning_on_again_reloads_the_job_so_launchd_reads_the_new_plist() {
    let home = home().with_plist_running(Path::new(
        "/Applications/Old Trunk.app/Contents/MacOS/trunk",
    ));
    let fake = Fake::of(Mac {
        loaded: true,
        ..sharable()
    });

    turn_on(&activity(), &fake, &home.host(), &secret(), &patient())
        .await
        .unwrap();

    assert_eq!(fake.calls(), ["bootout", "bootstrap", "map"]);
    assert_eq!(fake.mac().listener, Listener::Program(PROGRAM.into()));
}

#[tokio::test]
async fn turning_on_a_mac_more_than_one_person_signs_in_to_is_refused_before_anything_is_touched() {
    let home = home();
    let fake = Fake::of(Mac {
        accounts: vec!["ada", "eve"],
        ..sharable()
    });

    let refused = turn_on(&activity(), &fake, &home.host(), &secret(), &patient()).await;

    assert!(
        refused
            .unwrap_err()
            .message
            .contains("more than one account")
    );
    assert_eq!(fake.calls(), Vec::<&str>::new());
    assert!(!home.places.plist.exists());
}

#[tokio::test]
async fn a_system_other_than_macos_refuses_turn_on() {
    let refused = turn_on(
        &activity(),
        &Fake::of(sharable()),
        &Host::OtherSystem,
        &secret(),
        &patient(),
    )
    .await;

    assert_eq!(
        refused.unwrap_err().message,
        "Sharing cannot be turned on: sharing is available on macOS"
    );
}

#[tokio::test]
async fn a_listener_that_does_not_start_in_time_is_reported_with_its_last_exit() {
    let home = home();
    let fake = Fake::of(Mac {
        starts: false,
        exits_with: Some("this Mac does not share"),
        ..sharable()
    })
    .writing_its_last_exit_to(&home.places.last_exit);

    let refused = turn_on(&activity(), &fake, &home.host(), &secret(), &hurried()).await;

    assert_eq!(
        refused.unwrap_err().message,
        "The listener is not answering: this Mac does not share"
    );
    assert_eq!(fake.calls(), ["bootstrap"]);
}

#[tokio::test]
async fn a_mapping_tailscale_did_not_make_is_reported() {
    let home = home();
    let fake = Fake::of(Mac {
        maps: false,
        ..sharable()
    });

    let refused = turn_on(&activity(), &fake, &home.host(), &secret(), &patient()).await;

    assert!(refused.unwrap_err().message.contains("HTTPS"));
}

#[tokio::test]
async fn a_mapping_tailscale_refused_is_reported_with_what_it_said() {
    let home = home();
    let fake = Fake::of(Mac {
        failing: &["map"],
        ..sharable()
    });

    let refused = turn_on(&activity(), &fake, &home.host(), &secret(), &patient()).await;

    assert_eq!(refused.unwrap_err().message, "map failed");
}

#[tokio::test]
async fn turning_on_does_not_report_a_last_exit_from_an_earlier_run() {
    let home = home();
    last_exit::write(
        &home.places.last_exit,
        SystemTime::UNIX_EPOCH,
        "ended when told to",
    )
    .unwrap();
    let fake = Fake::of(Mac {
        starts: false,
        ..sharable()
    });

    let refused = turn_on(&activity(), &fake, &home.host(), &secret(), &hurried()).await;

    assert_eq!(
        refused.unwrap_err().message,
        "The listener is not answering: it did not start in time"
    );
}
