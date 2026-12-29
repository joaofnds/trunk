pub(super) fn prefs(json: &str) -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    std::fs::write(data.path().join("trunk-prefs.json"), json).unwrap();

    data
}
