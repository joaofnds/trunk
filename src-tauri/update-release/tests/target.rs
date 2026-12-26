use trunk_update_release::{Target, stable_version};

fn assert_published_as(name: &str, package: &str) {
    let target: Target = serde_json::from_value(name.into()).unwrap();

    assert_eq!(target.name(), name);
    assert_eq!(target.package(&stable_version("1.2.3").unwrap()), package);
}

#[test]
fn the_apple_silicon_app_is_published_as_an_archive() {
    assert_published_as("darwin-aarch64", "Trunk_1.2.3_aarch64.app.tar.gz");
}

#[test]
fn the_intel_mac_app_is_published_as_an_archive() {
    assert_published_as("darwin-x86_64", "Trunk_1.2.3_x64.app.tar.gz");
}

#[test]
fn the_windows_setup_is_published_as_a_program() {
    assert_published_as("windows-x86_64-nsis", "Trunk_1.2.3_x64-setup.exe");
}

#[test]
fn the_windows_installer_package_is_published_in_english() {
    assert_published_as("windows-x86_64-msi", "Trunk_1.2.3_x64_en-US.msi");
}

#[test]
fn the_linux_app_is_published_as_an_appimage() {
    assert_published_as("linux-x86_64-appimage", "Trunk_1.2.3_amd64.AppImage");
}

#[test]
fn an_unknown_target_is_refused() {
    assert!(serde_json::from_value::<Target>("freebsd-x86_64".into()).is_err());
}
