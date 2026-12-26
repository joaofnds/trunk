mod release_folder;

use release_folder::ReleaseFolder;

const PACKAGE: &str = "Trunk_2.0.0_aarch64.app.tar.gz";

#[test]
fn packages_lists_the_file_each_target_updates_from() {
    let folder = ReleaseFolder::updating(&["darwin-aarch64", "windows-x86_64-nsis"]);

    let listed = folder.run(&["packages", "targets.json", "2.0.0"]);

    assert!(listed.status.success(), "{listed:?}");
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        "Trunk_2.0.0_aarch64.app.tar.gz\nTrunk_2.0.0_x64-setup.exe\n"
    );
}

#[test]
fn feed_describes_the_signed_packages() {
    let folder = ReleaseFolder::updating(&["darwin-aarch64"]).with_signed_package();

    let made = folder.run(&["feed", "targets.json", "tauri.conf.json", "2.0.0", "."]);

    assert!(made.status.success(), "{made:?}");
    let feed: serde_json::Value = serde_json::from_slice(&made.stdout).unwrap();
    assert_eq!(feed["version"], "2.0.0");
    assert_eq!(
        feed["platforms"]["darwin-aarch64"]["minimumOsVersion"],
        "13.3"
    );
}

#[test]
fn feed_refuses_a_target_whose_package_is_missing() {
    let folder =
        ReleaseFolder::updating(&["darwin-aarch64", "darwin-x86_64"]).with_signed_package();

    let made = folder.run(&["feed", "targets.json", "tauri.conf.json", "2.0.0", "."]);

    assert!(!made.status.success());
    assert_eq!(String::from_utf8(made.stdout).unwrap(), "");
    assert!(
        String::from_utf8(made.stderr)
            .unwrap()
            .contains("Trunk_2.0.0_x64.app.tar.gz")
    );
}

#[test]
fn feed_says_which_package_it_refuses() {
    let folder = ReleaseFolder::updating(&["darwin-aarch64"]).with_signed_package();
    folder.write(PACKAGE, "changed after it was signed");

    let made = folder.run(&["feed", "targets.json", "tauri.conf.json", "2.0.0", "."]);

    assert!(!made.status.success());
    assert_eq!(
        String::from_utf8(made.stderr).unwrap(),
        "the darwin-aarch64 package is not signed with the key the app trusts\n"
    );
}

#[test]
fn an_unknown_command_is_refused_with_the_usage() {
    let folder = ReleaseFolder::updating(&["darwin-aarch64"]);

    let made = folder.run(&["sign", "targets.json", "2.0.0"]);

    assert!(!made.status.success());
    assert!(
        String::from_utf8(made.stderr)
            .unwrap()
            .starts_with("usage: ")
    );
}
