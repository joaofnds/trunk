use serde_json::json;

use crate::machines::connection::opening::opening;
use crate::machines::reach::Failure;

pub(super) fn ours(version: &str) -> semver::Version {
    semver::Version::parse(version).unwrap()
}

pub(super) fn refusal_of_a_server_on(version: &str, ours: &semver::Version) -> Failure {
    let hello = json!({ "trunk": version, "beatMs": 1000, "maxRequestBytes": 1024 });
    let output = format!("{hello}\n").into_bytes();

    opening(&mut output.as_slice(), ours).unwrap_err()
}
