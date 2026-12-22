use super::*;

const INSTALLED: &str = "/Applications/Trunk.app/Contents/MacOS/trunk";

const STORE: &str = "/Users/ada/store";

#[test]
fn the_plist_runs_the_listener_on_its_port_and_again_only_when_it_fails_reading_the_guis_data_folder()
 {
    let expected = plist::Value::from_reader_xml(
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>Label</key><string>com.joaofnds.trunk.serve</string>
  <key>ProgramArguments</key>
  <array><string>{INSTALLED}</string><string>serve</string><string>--port</string><string>47811</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
  <key>ProcessType</key><string>Interactive</string>
  <key>ExitTimeOut</key><integer>30</integer>
  <key>AssociatedBundleIdentifiers</key><array><string>com.joaofnds.trunk</string></array>
  <key>StandardOutPath</key><string>/dev/null</string>
  <key>StandardErrorPath</key><string>/dev/null</string>
  <key>EnvironmentVariables</key><dict><key>TRUNK_DATA_DIR</key><string>/Users/ada/store</string></dict>
</dict></plist>"#
        )
        .as_bytes(),
    )
    .unwrap();

    let agent: plist::Value =
        plist::from_bytes(&written(Path::new(INSTALLED), Path::new(STORE))).unwrap();

    assert_eq!(agent, expected);
}

#[test]
fn the_program_a_plist_runs_reads_back() {
    assert_eq!(
        program_of(&written(Path::new(INSTALLED), Path::new(STORE))),
        Some(PathBuf::from(INSTALLED))
    );
    assert_eq!(program_of(b"not a plist"), None);
}

#[test]
fn the_plist_lives_among_the_accounts_launch_agents() {
    assert_eq!(
        plist_path(Path::new("/Users/ada")),
        Path::new("/Users/ada/Library/LaunchAgents/com.joaofnds.trunk.serve.plist")
    );
}

#[test]
fn the_released_trunk_in_either_applications_folder_shares() {
    let home = Path::new("/Users/ada");

    assert_eq!(refusal_to_share(Path::new(INSTALLED), home, RELEASED), None);
    assert_eq!(
        refusal_to_share(
            Path::new("/Users/ada/Applications/Trunk.app/Contents/MacOS/trunk"),
            home,
            RELEASED
        ),
        None
    );
}

/// Whether the released Trunk at `executable` is refused for where it runs from.
fn refused_where_it_runs(executable: &str) -> bool {
    refusal_to_share(Path::new(executable), Path::new("/Users/ada"), RELEASED).as_deref()
        == Some("Trunk is not installed in Applications")
}

#[test]
fn a_trunk_run_from_a_disk_image_does_not_share() {
    assert!(refused_where_it_runs(
        "/Volumes/Trunk/Trunk.app/Contents/MacOS/trunk"
    ));
}

#[test]
fn a_trunk_run_from_downloads_does_not_share() {
    assert!(refused_where_it_runs(
        "/Users/ada/Downloads/Trunk.app/Contents/MacOS/trunk"
    ));
}

#[test]
fn a_trunk_in_a_folder_inside_applications_does_not_share() {
    assert!(refused_where_it_runs(
        "/Applications/Tools/Trunk.app/Contents/MacOS/trunk"
    ));
}

#[test]
fn a_trunk_built_in_a_checkout_does_not_share() {
    assert!(refused_where_it_runs(
        "/Users/ada/code/trunk/src-tauri/target/debug/trunk"
    ));
}

#[test]
fn a_build_under_another_identifier_does_not_share() {
    let refused = refusal_to_share(
        Path::new(INSTALLED),
        Path::new("/Users/ada"),
        "com.joaofnds.trunk.dev",
    );

    assert!(refused.is_some_and(|why| why.contains("com.joaofnds.trunk.dev")));
}
