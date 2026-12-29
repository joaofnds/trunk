use std::sync::mpsc;

use super::tailscale_client::{signed_in, tailscale_printing};
use crate::machines::reach::Settings;
use crate::machines::reach::failure::Failure;

pub(super) fn reached_through(status: &serde_json::Value, machine: &str) -> String {
    failed_through(status, machine).why
}

pub(super) fn failed_through(status: &serde_json::Value, machine: &str) -> Failure {
    let (_client, program) = tailscale_printing(status);
    let settings =
        Settings::from_environment(|_| Some(program.display().to_string()), |_| false).unwrap();

    why_unreached(&settings, machine)
}

fn why_unreached(settings: &Settings, machine: &str) -> Failure {
    let (told, failures) = mpsc::channel();

    let _carrier = settings.reach(machine, move |failure| told.send(failure).unwrap());

    failures.recv().unwrap()
}

pub(super) fn failed_dialing(at: &str) -> Failure {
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

pub(super) fn where_nothing_listens() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();

    listener.local_addr().unwrap().to_string()
}

pub(super) fn assert_needs_a_change(status: &serde_json::Value, machine: &str) {
    let failure = failed_through(status, machine);

    assert!(failure.needs_a_change, "{failure:?}");
}
