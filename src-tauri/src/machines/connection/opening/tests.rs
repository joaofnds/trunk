use serde_json::json;

use super::*;
use crate::machines::reach::{needs_a_change, unreached};
use crate::serve::{Limits, wire};

#[test]
fn the_servers_first_message_says_how_often_a_beat_is_due() {
    let hello = wire::hello("/Users/ada", &Limits::SHIPPED);
    let output = format!("{hello}\n").into_bytes();

    let opening = opening(&mut output.as_slice(), &ours(env!("CARGO_PKG_VERSION"))).unwrap();

    assert_eq!(opening.beat, Limits::SHIPPED.beat);
}

fn ours(version: &str) -> semver::Version {
    semver::Version::parse(version).unwrap()
}

fn refusal_of_a_server_on(version: &str, ours: &semver::Version) -> std::io::Error {
    let hello = json!({ "trunk": version, "beatMs": 1000, "maxRequestBytes": 1024 });
    let output = format!("{hello}\n").into_bytes();

    opening(&mut output.as_slice(), ours).unwrap_err()
}

#[test]
fn a_server_on_an_older_trunk_is_refused_with_both_versions_and_how_to_update_it() {
    let refusal = refusal_of_a_server_on("0.79.1", &ours("0.79.2"));

    assert_eq!(
        refusal.to_string(),
        "it runs Trunk 0.79.1, older than this Mac's 0.79.2, so open Trunk there to update it"
    );
    assert!(needs_a_change(&refusal));
    assert_eq!(unreached(&refusal), Unreached::OtherVersion);
}

#[test]
fn a_server_on_a_newer_trunk_is_refused_with_both_versions_and_how_to_update_this_mac() {
    let refusal = refusal_of_a_server_on("0.80.0", &ours("0.79.2"));

    assert_eq!(
        refusal.to_string(),
        "it runs Trunk 0.80.0, newer than this Mac's 0.79.2, so update Trunk on this Mac"
    );
    assert!(needs_a_change(&refusal));
    assert_eq!(unreached(&refusal), Unreached::OtherVersion);
}

#[test]
fn a_first_message_with_a_version_that_is_none_is_not_understood() {
    let refusal = refusal_of_a_server_on("latest", &ours("0.79.2"));

    assert_eq!(refusal.kind(), std::io::ErrorKind::InvalidData);
}
