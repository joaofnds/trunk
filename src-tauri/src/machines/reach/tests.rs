use std::sync::mpsc;

use super::*;

fn tailscale_printing(status: &serde_json::Value) -> (tempfile::TempDir, std::path::PathBuf) {
    let client = tempfile::tempdir().unwrap();
    let printed = client.path().join("status.json");
    std::fs::write(&printed, status.to_string()).unwrap();
    let program = client.path().join("tailscale");
    std::fs::write(
        &program,
        format!("#!/bin/sh\ncat '{}'\n", printed.display()),
    )
    .unwrap();
    std::fs::set_permissions(
        &program,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();

    (client, program)
}

fn reached_through(status: &serde_json::Value, machine: &str) -> String {
    failed_through(status, machine).why
}

fn why_unreached(settings: &Settings, machine: &str) -> Failure {
    let (told, failures) = mpsc::channel();

    let _carrier = settings.reach(machine, move |failure| told.send(failure).unwrap());

    failures.recv().unwrap()
}

fn failed_through(status: &serde_json::Value, machine: &str) -> Failure {
    let (_client, program) = tailscale_printing(status);
    let settings =
        Settings::from_environment(|_| Some(program.display().to_string()), |_| false).unwrap();

    why_unreached(&settings, machine)
}

fn failed_dialing(at: &str) -> Failure {
    let (_client, program) = tailscale_printing(&signed_in(7, &[]));
    let settings = Settings::from_environment(
        |variable| match variable {
            "TRUNK_TAILNET_AT" => Some(at.to_owned()),
            "TRUNK_TAILNET_ROOT" => None,
            _ => Some(program.display().to_string()),
        },
        |_| false,
    )
    .unwrap();

    why_unreached(&settings, "delta")
}

fn where_nothing_listens() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();

    listener.local_addr().unwrap().to_string()
}

fn signed_in(self_user: u64, self_tags: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "BackendState": "Running",
        "Self": { "UserID": self_user, "DNSName": "here.tail1234.ts.net.", "Tags": self_tags },
        "User": { "7": { "LoginName": "ada@example.com" } },
        "Peer": {
            "nodekey:1": { "UserID": 7, "DNSName": "delta.tail1234.ts.net." },
            "nodekey:2": { "UserID": 8, "DNSName": "eve-laptop.tail1234.ts.net." },
        },
        "CurrentTailnet": { "MagicDNSSuffix": "tail1234.ts.net" },
    })
}

#[test]
fn a_name_no_machine_can_have_is_refused_before_tailscale_is_asked() {
    let failure = reached_through(&serde_json::json!("not a status"), "a b");

    assert_eq!(failure, "it is no name a machine can have");
}

#[test]
fn a_machine_signed_in_with_another_login_is_not_dialed() {
    assert_eq!(
        reached_through(&signed_in(7, &[]), "eve-laptop"),
        "it is not signed in to Tailscale with this machine's login"
    );
}

#[test]
fn a_name_of_this_machine_is_not_dialed() {
    assert_eq!(
        reached_through(&signed_in(7, &[]), "here"),
        "it is this machine, whose repositories open here without the tailnet"
    );
}

#[test]
fn a_name_of_this_machine_in_another_case_is_not_dialed() {
    assert_eq!(
        reached_through(&signed_in(7, &[]), "Here"),
        "it is this machine, whose repositories open here without the tailnet"
    );
}

#[test]
fn a_name_the_tailnet_has_no_machine_by_is_not_dialed() {
    assert_eq!(
        reached_through(&signed_in(7, &[]), "nowhere"),
        "the tailnet has no machine by that name"
    );
}

#[test]
fn tailscale_still_starting_on_this_machine_may_be_reached_by_trying_again() {
    let mut starting = signed_in(7, &[]);
    starting["BackendState"] = serde_json::json!("Starting");

    let failure = failed_through(&starting, "delta");

    assert!(!failure.needs_a_change, "{failure:?}");
}

mod a_change_is_needed_before_dialing {
    use super::*;

    fn assert_needs_a_change(status: &serde_json::Value, machine: &str) {
        let failure = failed_through(status, machine);

        assert!(failure.needs_a_change, "{failure:?}");
    }

    #[test]
    fn a_machine_signed_in_with_another_login() {
        assert_needs_a_change(&signed_in(7, &[]), "eve-laptop");
    }

    #[test]
    fn this_machine() {
        assert_needs_a_change(&signed_in(7, &[]), "here");
    }

    #[test]
    fn a_name_the_tailnet_does_not_hold() {
        assert_needs_a_change(&signed_in(7, &[]), "nowhere");
    }

    #[test]
    fn a_machine_dialed_from_a_tagged_one() {
        assert_needs_a_change(&signed_in(9, &["tag:ci"]), "delta");
    }
}

#[test]
fn tailscale_not_connected_on_this_machine_needs_a_change_first() {
    let mut stopped = signed_in(7, &[]);
    stopped["BackendState"] = serde_json::json!("Stopped");

    let failure = failed_through(&stopped, "delta");

    assert_eq!(failure.why, "Tailscale is not connected on this machine");
    assert!(failure.needs_a_change);
}

#[test]
fn a_machine_that_refuses_the_connection_needs_a_change_first() {
    let failure = failed_dialing(&where_nothing_listens());

    assert_eq!(failure.why, "Trunk is not sharing there");
    assert!(failure.needs_a_change);
    assert_eq!(failure.reason, Unreached::NotSharing);
}

#[test]
fn a_machine_that_cannot_be_connected_to_otherwise_may_answer_a_later_try() {
    let failure = failed_dialing("255.255.255.255:47801");

    assert_eq!(failure.why, "it could not be reached");
    assert!(!failure.needs_a_change);
}

#[test]
fn a_tagged_machine_dials_no_machine() {
    assert_eq!(
        reached_through(&signed_in(9, &["tag:ci"]), "delta"),
        "this machine is tagged in Tailscale, so no machine is its own"
    );
}
