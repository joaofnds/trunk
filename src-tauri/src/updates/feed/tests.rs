use super::*;
use crate::updates::fixture::{PACKAGE, released_feed, updating_app};
use trunk_git::error::Code;

fn offer(target: Target, feed: &Value) -> Result<Option<Update>, TrunkError> {
    let app = updating_app();

    offered(app.handle(), target, feed.to_string().as_bytes())
}

fn code<T>(result: Result<T, TrunkError>) -> Option<Code> {
    result.err().map(|error| error.code)
}

#[test]
fn the_targets_in_the_repository_are_ones_a_release_publishes() {
    assert!(
        serde_json::from_str::<Vec<Target>>(include_str!("../../../updater-targets.json")).is_ok()
    );
}

#[test]
fn a_target_is_turned_on_only_with_a_key_to_check_its_packages() {
    let config: Value = serde_json::from_str(include_str!("../../../tauri.conf.json")).unwrap();

    assert!(targets().is_empty() || config["plugins"]["updater"]["pubkey"] != "");
}

#[test]
fn a_released_update_is_offered() {
    let update = offer(Target::MacAppleSilicon, &released_feed("13.3"));

    assert_eq!(
        update.unwrap().map(|update| update.version).as_deref(),
        Some("2.0.0")
    );
}

#[cfg(target_os = "macos")]
#[test]
fn a_release_that_needs_a_newer_macos_is_not_offered() {
    let update = offer(Target::MacAppleSilicon, &released_feed("99.0"));

    assert_eq!(code(update), Some(Code::UpdateUnsupported));
}

#[test]
fn a_feed_that_leaves_this_target_out_is_refused() {
    let update = offer(Target::LinuxAppImage, &released_feed("13.3"));

    assert_eq!(code(update), Some(Code::UpdateUntrusted));
}

#[test]
fn a_released_package_is_accepted() {
    let update = offer(Target::MacAppleSilicon, &released_feed("13.3"));

    assert_eq!(verify(&update.unwrap().unwrap(), PACKAGE), Ok(()));
}

#[test]
fn a_changed_package_is_refused() {
    let update = offer(Target::MacAppleSilicon, &released_feed("13.3"));

    let verified = verify(&update.unwrap().unwrap(), b"changed");

    assert_eq!(code(verified), Some(Code::UpdateUntrusted));
}

#[test]
fn a_package_released_for_another_target_is_refused() {
    let mut feed = released_feed("13.3");
    feed["platforms"]["darwin-x86_64"] = feed["platforms"]["darwin-aarch64"].clone();
    let update = offer(Target::MacIntel, &feed);

    let verified = verify(&update.unwrap().unwrap(), PACKAGE);

    assert_eq!(code(verified), Some(Code::UpdateUntrusted));
}
