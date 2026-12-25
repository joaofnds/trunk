use super::*;
use serde_json::{Value, json};

fn feed() -> Value {
    json!({"version":"2.0.0","platforms":{"darwin-aarch64":{
        "url":"https://github.com/joaofnds/trunk/releases/download/v2.0.0/Trunk.app.tar.gz",
        "signature":"unused", "minimumOsVersion":"13.0", "size":4,
        "sha256":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
    }}})
}

fn policy() -> TargetPolicy {
    TargetPolicy {
        public_key: "unused".into(),
        minimum_os_version: "13.0".into(),
        acceptance_record: "unused".into(),
    }
}

fn assert_refused_with(path: &str, value: Value) {
    let mut changed = feed();
    *changed.pointer_mut(path).unwrap() = value;

    assert!(artifact(&changed, "darwin-aarch64", &policy()).is_err());
}

#[test]
fn a_stable_release_for_this_machine_is_accepted() {
    assert!(artifact(&feed(), "darwin-aarch64", &policy()).is_ok());
}

#[test]
fn a_prerelease_is_refused() {
    assert_refused_with("/version", json!("2.0.0-beta.1"));
}

#[test]
fn another_oldest_supported_system_is_refused() {
    assert_refused_with("/platforms/darwin-aarch64/minimumOsVersion", json!("14.0"));
}

#[test]
fn an_oversized_artifact_is_refused() {
    assert_refused_with(
        "/platforms/darwin-aarch64/size",
        json!(MAX_ARTIFACT_BYTES + 1),
    );
}

#[test]
fn an_artifact_from_another_release_is_refused() {
    assert_refused_with(
        "/platforms/darwin-aarch64/url",
        json!("https://github.com/joaofnds/trunk/releases/download/v1.0.0/Trunk.app.tar.gz"),
    );
}

#[test]
fn an_artifact_outside_the_release_is_refused() {
    assert_refused_with(
        "/platforms/darwin-aarch64/url",
        json!("https://github.com/joaofnds/trunk/releases/download/v2.0.0/nested/Trunk.app.tar.gz"),
    );
}

#[test]
fn an_artifact_with_no_name_is_refused() {
    assert_refused_with(
        "/platforms/darwin-aarch64/url",
        json!("https://github.com/joaofnds/trunk/releases/download/v2.0.0/"),
    );
}
