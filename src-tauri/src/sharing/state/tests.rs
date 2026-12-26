use std::future::Future;
use std::path::Path;
use std::task::{Context, Waker};
use std::time::SystemTime;

use trunk_git::error::{Code, TrunkError};

use super::*;
use crate::serve::last_exit;
use crate::sharing::agent::TARGET;
use crate::sharing::fixture::{
    Fake, HOST_NAME, Mac, PROGRAM, connected, home, mapped, on, sharable,
};
use crate::sharing::system::Listener;
use crate::tailscale::Status;

#[tokio::test]
async fn a_mac_with_none_of_sharing_is_off_and_offers_only_turn_on() {
    let home = home();

    let state = read(&Fake::of(sharable()), &home.host()).await;

    assert_eq!(state.kind, Kind::Off);
    assert!(state.can_turn_on && !state.can_turn_off);
}

#[tokio::test]
async fn a_mac_that_became_unavailable_while_sharing_still_offers_turn_off() {
    let home = home().with_plist();
    let fake = Fake::of(Mac {
        accounts: vec!["ada", "eve"],
        ..on()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert!(!state.can_turn_on && state.can_turn_off);
}

/// The pieces of sharing that a look asks for without first hearing of another.
const PIECES: usize = 5;

#[test]
fn every_piece_of_sharing_is_asked_for_at_the_same_time() {
    let home = home();
    let host = home.host();
    let fake = Fake::of(sharable()).answering_nothing();
    let reading = std::pin::pin!(read(&fake, &host));

    let asked = reading.poll(&mut Context::from_waker(Waker::noop()));

    assert!(asked.is_pending());
    assert_eq!(fake.unanswered(), PIECES);
}

#[tokio::test]
async fn a_trunk_listener_launchd_did_not_start_blocks_sharing_and_is_named() {
    let home = home();
    let fake = Fake::of(Mac {
        listener: Listener::Program(PROGRAM.into()),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::BlockedBySquatter);
    assert_eq!(state.squatter.as_deref(), Some(PROGRAM));
}

#[tokio::test]
async fn a_listener_running_the_program_the_plist_names_is_sharings_own() {
    let earlier = Path::new("/Applications/Old Trunk.app/Contents/MacOS/trunk");
    let home = home().with_plist_running(earlier).with_secret();
    let fake = Fake::of(Mac {
        mapping: Some(home.mapped()),
        listener: Listener::Program(earlier.into()),
        ..on()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::On);
}

#[tokio::test]
async fn a_mapping_to_the_listener_behind_another_secret_than_its_own_is_partly_on() {
    let home = home().with_plist().with_secret();

    let state = read(&Fake::of(on()), &home.host()).await;

    assert_eq!(state.kind, Kind::PartlyOn);
    assert!(state.can_turn_on && state.can_turn_off);
}

#[tokio::test]
async fn a_mapping_to_the_listener_behind_its_own_secret_is_on() {
    let home = home().with_plist().with_secret();
    let fake = Fake::of(Mac {
        mapping: Some(home.mapped()),
        ..on()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::On);
}

#[tokio::test]
async fn a_mapping_to_another_port_that_starts_with_the_listeners_is_not_trunks() {
    let home = home();
    let fake = Fake::of(Mac {
        mapping: Some(format!("{TARGET}9")),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::BlockedByMapping);
}

#[tokio::test]
async fn a_mac_more_than_one_person_signs_in_to_cannot_share_and_names_them() {
    let home = home();
    let fake = Fake::of(Mac {
        accounts: vec!["ada", "eve"],
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert_eq!(
        state.reasons,
        ["more than one account can sign in to this Mac: ada, eve"]
    );
    assert!(!state.can_turn_on && !state.can_turn_off);
}

#[tokio::test]
async fn a_mac_that_signs_in_accounts_of_a_directory_server_cannot_share_and_names_it() {
    let home = home();
    let fake = Fake::of(Mac {
        directories: vec!["/LDAPv3/ldap.example.com"],
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert_eq!(
        state.reasons,
        [
            "accounts of a directory server can sign in too, which Trunk cannot count: /LDAPv3/ldap.example.com"
        ]
    );
}

#[tokio::test]
async fn every_reason_a_mac_cannot_share_is_listed() {
    let mut home = home();
    home.places.cannot_share = Some("Trunk is not installed in Applications".into());
    let fake = Fake::of(Mac {
        tailscale: Ok(Status {
            login: None,
            magic_dns: false,
            https: false,
            macs: Vec::new(),
            ..connected()
        }),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(
        state.reasons,
        [
            "this Mac is tagged in Tailscale, so it belongs to no login",
            "MagicDNS is off for this tailnet",
            "HTTPS certificates are off for this tailnet",
            "Trunk is not installed in Applications",
        ]
    );
}

#[tokio::test]
async fn a_mac_whose_launch_agent_will_not_read_cannot_share_and_says_so() {
    let home = home().with_a_plist_that_will_not_read();

    let state = read(&Fake::of(sharable()), &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    let agent = format!(
        "the launch agent {} could not be read: ",
        home.places.plist.display()
    );
    assert!(
        matches!(&state.reasons[..], [reason] if reason.starts_with(&agent)),
        "{:?}",
        state.reasons
    );
}

#[tokio::test]
async fn a_mac_whose_tailscale_cannot_say_how_it_stands_cannot_share_for_that_one_reason() {
    let home = home();
    let fake = Fake::of(Mac {
        tailscale: Err(TrunkError::new(
            Code::SharingUnanswered,
            "Tailscale is not connected on this machine",
        )),
        failing: &["mapping"],
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert_eq!(
        state.reasons,
        ["Tailscale is not connected on this machine"]
    );
}

#[tokio::test]
async fn a_mac_on_a_tailnet_is_named_by_its_name_there() {
    let home = home();

    let state = read(&Fake::of(sharable()), &home.host()).await;

    assert_eq!(
        state.machine,
        Some(Machine {
            name: "delta".into(),
        })
    );
}

#[tokio::test]
async fn a_mac_whose_tailscale_cannot_say_how_it_stands_is_named_by_its_host_name() {
    let home = home();
    let fake = Fake::of(Mac {
        tailscale: Err(TrunkError::new(
            Code::SharingUnanswered,
            "Tailscale is not connected on this machine",
        )),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(
        state.machine,
        Some(Machine {
            name: HOST_NAME.into(),
        })
    );
}

#[tokio::test]
async fn a_mac_is_named_by_the_short_name_its_tailnet_gives_it() {
    let home = home();
    let fake = Fake::of(Mac {
        tailscale: Ok(Status {
            name: "Delta.tail1234.ts.net".into(),
            ..connected()
        }),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(
        state.machine.map(|machine| machine.name).as_deref(),
        Some("delta")
    );
}

#[tokio::test]
async fn a_mac_whose_tailnet_name_has_no_first_label_is_named_by_its_host_name() {
    let home = home();
    let fake = Fake::of(Mac {
        tailscale: Ok(Status {
            name: ".tail1234.ts.net".into(),
            ..connected()
        }),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(
        state.machine.map(|machine| machine.name).as_deref(),
        Some(HOST_NAME)
    );
}

#[tokio::test]
async fn a_mac_with_no_name_on_a_tailnet_or_its_network_names_no_machine() {
    let home = home();
    let fake = Fake::of(Mac {
        tailscale: Err(TrunkError::new(
            Code::SharingUnanswered,
            "Tailscale is not connected on this machine",
        )),
        host_name: None,
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.machine, None);
}

#[tokio::test]
async fn a_mac_says_the_port_its_other_macs_reach_it_at() {
    let home = home();

    let state = read(&Fake::of(sharable()), &home.host()).await;

    assert_eq!(state.port, 47801);
}

#[tokio::test]
async fn a_mac_says_how_long_a_push_is_given_once_sharing_turns_off() {
    let home = home();

    let state = read(&Fake::of(sharable()), &home.host()).await;

    assert_eq!(state.cut_after_seconds, TIME_FOR_SESSIONS.as_secs());
}

#[tokio::test]
async fn a_system_other_than_macos_names_no_machine() {
    let state = read(&Fake::of(sharable()), &Host::OtherSystem).await;

    assert_eq!(state.machine, None);
}

#[tokio::test]
async fn a_system_other_than_macos_reads_as_one_where_sharing_is_not_built() {
    let state = read(&Fake::of(sharable()), &Host::OtherSystem).await;

    assert_eq!(state.kind, Kind::OtherSystem);
    assert_eq!(state.reasons, Vec::<String>::new());
    assert!(!state.can_turn_on && !state.can_turn_off);
}

#[tokio::test]
async fn a_mac_whose_launchd_cannot_say_whether_the_job_is_loaded_cannot_share_and_says_why() {
    let home = home();
    let fake = Fake::of(Mac {
        failing: &["loaded"],
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert_eq!(state.reasons, ["loaded failed"]);
}

#[tokio::test]
async fn a_mac_whose_accounts_cannot_be_listed_cannot_share_and_says_why() {
    let home = home();
    let fake = Fake::of(Mac {
        failing: &["accounts"],
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert_eq!(state.reasons, ["accounts failed"]);
}

#[tokio::test]
async fn a_mac_whose_launchd_cannot_say_what_login_items_turned_off_cannot_share_and_says_why() {
    let home = home();
    let fake = Fake::of(Mac {
        failing: &["disabled"],
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert_eq!(state.reasons, ["disabled failed"]);
}

#[tokio::test]
async fn a_mac_whose_serve_mapping_cannot_be_read_cannot_share_and_says_why() {
    let home = home();
    let fake = Fake::of(Mac {
        failing: &["mapping"],
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert_eq!(state.reasons, ["mapping failed"]);
}

#[tokio::test]
async fn a_look_at_the_listeners_port_that_fails_is_a_reason_and_names_no_squatter() {
    let home = home();
    let fake = Fake::of(Mac {
        failing: &["listener"],
        another_account_listens: true,
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::Unavailable);
    assert_eq!(state.reasons, ["listener failed"]);
    assert_eq!(state.squatter, None);
}

#[tokio::test]
async fn a_process_of_another_account_on_the_listeners_port_blocks_sharing() {
    let home = home();
    let fake = Fake::of(Mac {
        another_account_listens: true,
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::BlockedBySquatter);
    assert_eq!(
        state.squatter.as_deref(),
        Some("a process of another account")
    );
}

#[tokio::test]
async fn a_port_mapped_elsewhere_blocks_sharing_and_is_named() {
    let home = home();
    let elsewhere = "http://127.0.0.1:3773";
    let fake = Fake::of(Mac {
        mapping: Some(elsewhere.into()),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::BlockedByMapping);
    assert_eq!(state.mapping.as_deref(), Some(elsewhere));
    assert!(!state.can_turn_on);
}

#[tokio::test]
async fn another_program_on_the_listeners_port_blocks_sharing() {
    let home = home();
    let fake = Fake::of(Mac {
        listener: Listener::Program("/usr/bin/nc".into()),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::BlockedBySquatter);
    assert_eq!(state.squatter.as_deref(), Some("/usr/bin/nc"));
    assert!(!state.can_turn_on);
}

#[tokio::test]
async fn a_listener_turned_off_in_login_items_is_not_turned_back_on() {
    let home = home().with_plist();
    let fake = Fake::of(Mac {
        disabled: true,
        mapping: Some(mapped()),
        ..sharable()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::TurnedOffInLoginItems);
    assert!(!state.can_turn_on && state.can_turn_off);
}

#[tokio::test]
async fn sharing_on_with_no_listener_says_why_it_stopped() {
    let home = home().with_plist().with_secret();
    last_exit::write(
        &home.places.last_exit,
        SystemTime::UNIX_EPOCH,
        "Trunk could not read its accounts",
    )
    .unwrap();
    let fake = Fake::of(Mac {
        mapping: Some(home.mapped()),
        listener: Listener::Nobody,
        loaded: false,
        ..on()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.kind, Kind::OnNotAnswering);
    assert_eq!(
        state.stopped.as_deref(),
        Some("Trunk could not read its accounts")
    );
    assert!(state.can_turn_on && state.can_turn_off);
}

#[tokio::test]
async fn sharing_on_with_no_listener_and_no_last_exit_says_it_stopped() {
    let home = home().with_plist().with_secret();
    let fake = Fake::of(Mac {
        mapping: Some(home.mapped()),
        listener: Listener::Nobody,
        ..on()
    });

    let state = read(&fake, &home.host()).await;

    assert_eq!(state.stopped.as_deref(), Some("the listener stopped"));
}

#[tokio::test]
async fn a_plist_alone_is_partly_on() {
    let home = home().with_plist();

    let state = read(&Fake::of(sharable()), &home.host()).await;

    assert_eq!(state.kind, Kind::PartlyOn);
    assert!(state.can_turn_on && state.can_turn_off);
}
