use super::*;

fn prepared() -> Record {
    Record {
        adopted_for: Some("/Applications/Trunk.app/Contents/MacOS/trunk".into()),
        intent: Some(Intent {
            from_version: "1.0.0".into(),
            to_version: "1.1.0".into(),
            target: "darwin-aarch64".into(),
            artifact_sha256: "0123456789abcdef".repeat(4),
        }),
    }
}

#[test]
fn missing_state_starts_without_adoption_or_intent() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(load(dir.path()).unwrap(), Record::default());
}

#[test]
fn intent_survives_reloading_the_saved_record() {
    let dir = tempfile::tempdir().unwrap();
    let record = prepared();

    save(dir.path(), &record).unwrap();

    assert_eq!(load(dir.path()).unwrap(), record);
}

#[test]
fn corrupt_state_is_preserved_and_refuses_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    std::fs::write(&path, b"{partial").unwrap();

    assert!(load(dir.path()).is_err());
    assert!(save(dir.path(), &Record::default()).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"{partial");
}

#[test]
fn a_record_at_the_size_boundary_is_readable() {
    let dir = tempfile::tempdir().unwrap();
    let record = prepared();
    let mut bytes = serde_json::to_vec(&record).unwrap();
    bytes.resize(usize::try_from(MAX_RECORD_BYTES).unwrap(), b' ');
    std::fs::write(dir.path().join(FILE_NAME), bytes).unwrap();

    assert_eq!(load(dir.path()).unwrap(), record);
}

#[test]
fn oversized_state_is_preserved_and_refuses_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE_NAME);
    let oversized = vec![b' '; usize::try_from(MAX_RECORD_BYTES).unwrap() + 1];
    std::fs::write(&path, &oversized).unwrap();

    assert!(load(dir.path()).is_err());
    assert!(save(dir.path(), &Record::default()).is_err());
    assert_eq!(std::fs::read(path).unwrap(), oversized);
}

#[test]
fn a_failed_replacement_preserves_the_recorded_intent() {
    let dir = tempfile::tempdir().unwrap();
    let record = prepared();
    save(dir.path(), &record).unwrap();
    std::fs::create_dir(dir.path().join("trunk-updater.json.tmp")).unwrap();

    assert!(save(dir.path(), &Record::default()).is_err());
    assert_eq!(load(dir.path()).unwrap(), record);
}

#[test]
fn an_oversized_new_record_preserves_the_recorded_intent() {
    let dir = tempfile::tempdir().unwrap();
    let record = prepared();
    save(dir.path(), &record).unwrap();
    let oversized = Record {
        adopted_for: Some("a".repeat(8192)),
        intent: None,
    };

    assert!(save(dir.path(), &oversized).is_err());
    assert_eq!(load(dir.path()).unwrap(), record);
}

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
