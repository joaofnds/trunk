use super::*;

fn prepared() -> Record {
    Record {
        installing: Some(Version::new(1, 1, 0)),
    }
}

#[test]
fn missing_state_starts_with_nothing_being_installed() {
    let dir = tempfile::tempdir().unwrap();

    assert_eq!(load(dir.path()).unwrap(), Record::default());
}

#[test]
fn the_version_being_installed_survives_a_restart() {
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
fn a_failed_replacement_preserves_the_record() {
    let dir = tempfile::tempdir().unwrap();
    let record = prepared();
    save(dir.path(), &record).unwrap();
    std::fs::create_dir(dir.path().join("trunk-updater.json.tmp")).unwrap();

    assert!(save(dir.path(), &Record::default()).is_err());
    assert_eq!(load(dir.path()).unwrap(), record);
}

#[test]
fn a_record_the_disk_refuses_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let occupied = dir.path().join("trunk-updater.json.tmp");
    std::fs::create_dir(&occupied).unwrap();
    let why = File::create(&occupied).unwrap_err();

    let refused = save(dir.path(), &Record::default()).unwrap_err();

    assert_eq!(
        refused,
        unusable(format!("Update state could not be saved: {why}"))
    );
}

#[test]
fn an_oversized_new_record_preserves_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let record = prepared();
    save(dir.path(), &record).unwrap();
    let oversized = Record {
        installing: Some(format!("1.0.0-{}", "a".repeat(8192)).parse().unwrap()),
    };

    assert!(save(dir.path(), &oversized).is_err());
    assert_eq!(load(dir.path()).unwrap(), record);
}
