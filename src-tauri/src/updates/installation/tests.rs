use super::*;

#[test]
fn a_direct_mac_bundle_has_the_required_executable_layout() {
    assert!(mac_bundle_executable(Path::new(
        "/Applications/Trunk.app/Contents/MacOS/trunk"
    )));
}

#[test]
fn an_unbundled_executable_is_ineligible() {
    assert!(!mac_bundle_executable(Path::new("/usr/local/bin/trunk")));
}

#[test]
fn a_mounted_installer_is_ineligible() {
    assert!(!mac_bundle_executable(Path::new(
        "/Volumes/Trunk/Trunk.app/Contents/MacOS/trunk"
    )));
}

#[test]
fn a_translocated_bundle_is_ineligible() {
    assert!(!mac_bundle_executable(Path::new(
        "/private/var/folders/x/AppTranslocation/id/Trunk.app/Contents/MacOS/trunk"
    )));
}

#[test]
fn a_homebrew_bundle_is_ineligible() {
    assert!(!mac_bundle_executable(Path::new(
        "/opt/homebrew/Caskroom/trunk/1.0/Trunk.app/Contents/MacOS/trunk"
    )));
}

#[test]
fn a_managed_linux_executable_is_ineligible() {
    assert!(blocked_path(Path::new("/nix/store/package/bin/trunk")));
}

#[test]
fn a_development_executable_is_ineligible() {
    assert_eq!(installation(&Environment::default()), None);
}
