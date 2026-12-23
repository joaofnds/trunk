use serde_json::json;

use crate::common::application::{ApplicationHarness, invoke};

#[test]
fn a_manual_installation_checks_the_injected_release_through_real_ipc() {
    let releases = trunk_lib::ReleaseSource::new(|| async {
        Ok(
            br#"{"tag_name":"v999.0.0","draft":false,"prerelease":false,"body":"A new release"}"#
                .to_vec(),
        )
    });
    let host = ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk"))
        .with_releases(releases)
        .boot();
    let caller = host.caller();

    let checked = invoke(caller, "updates_check", json!({})).unwrap();

    assert_eq!(checked["phase"], "available");
    assert_eq!(checked["version"], "999.0.0");
    assert_eq!(checked["notes"], "A new release");
    assert_eq!(checked["eligible"], false);
    assert_eq!(
        invoke(caller, "updates_status", json!({})).unwrap(),
        checked
    );
}
